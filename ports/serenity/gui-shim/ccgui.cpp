/* ccgui.cpp — the LibGUI half of the CadCraft SerenityOS frontend.
 *
 * This file only knows how to be a window: create the application, host one widget, keep one
 * Gfx::Bitmap, hand Rust a pixel buffer per paint, forward input, and quit. Every decision about
 * what a frame contains lives in Rust (see crates/serenity-gui).
 */

#include "ccgui.h"

#include <string.h>

#include <AK/Debug.h>
#include <AK/StringView.h>
#include <AK/Vector.h>
#include <LibCore/EventLoop.h>
#include <LibGfx/Color.h>
#include <LibGfx/Font/FontDatabase.h>
#include <LibGfx/Painter.h>
#include <LibGUI/Application.h>
#include <LibGUI/Clipboard.h>
#include <LibCore/StandardPaths.h>
#include <LibGUI/Desktop.h>
#include <LibGUI/FilePicker.h>
#include <LibGUI/FileTypeFilter.h>
#include <LibGUI/Event.h>
#include <LibGUI/Widget.h>
#include <LibGUI/Painter.h>
#include <LibGUI/Window.h>
#include <LibGfx/Bitmap.h>
#include <LibGfx/Painter.h>

namespace {

CcGuiHost const* g_host { nullptr };
void* g_ctx { nullptr };
GUI::Window* g_window { nullptr };
/// the window's icon, kept alive as long as the window uses it (`set_icon` does not take ownership of a raw bitmap)
RefPtr<Gfx::Bitmap> g_icon;
GUI::Widget* g_canvas { nullptr };
/// The application object, so a menu's Quit can end the event loop from the Rust side.
GUI::Application* g_application { nullptr };

int mods_of(u8 modifiers)
{
    int mods = 0;
    if (modifiers & Mod_Shift)
        mods |= 1;
    if (modifiers & Mod_Ctrl)
        mods |= 2;
    if (modifiers & Mod_Alt)
        mods |= 4;
    if (modifiers & Mod_Super)
        mods |= 8;
    return mods;
}

/* SerenityOS's MouseButton bits are Primary = 1, Secondary = 2, Middle = 4 — the same three bits
 * the ABI documents, so no translation is needed beyond masking the rest (Back/Forward/Extra). */
int buttons_of(unsigned buttons)
{
    return static_cast<int>(buttons & 7u);
}

}

static bool g_extended_keys = false;

/* Defined below, after the ABI types it needs; the canvas calls it once per frame, after the blit. */
static void draw_recorded_text(GUI::Painter& painter);

class Canvas final : public GUI::Widget {
    C_OBJECT(Canvas)

public:
    virtual ~Canvas() override = default;

    virtual void paint_event(GUI::PaintEvent&) override
    {
        auto s = size();
        if (s.width() <= 0 || s.height() <= 0)
            return;
        ensure_surface(s.width(), s.height());
        if (!m_bitmap)
            return;
        if (g_host && g_host->paint)
            g_host->paint(g_ctx, m_pixels.data(), s.width(), s.height());
        // One copy per frame: 0xAARRGGBB -> Serenity's RGBA8888 scanlines.
        for (int y = 0; y < s.height(); ++y) {
            u8* dst = m_bitmap->scanline_u8(y);
            auto const* src = m_pixels.data() + static_cast<size_t>(y) * static_cast<size_t>(s.width());
            for (int x = 0; x < s.width(); ++x) {
                u32 p = src[x];
                dst[0] = static_cast<u8>((p >> 16) & 0xFFu);
                dst[1] = static_cast<u8>((p >> 8) & 0xFFu);
                dst[2] = static_cast<u8>(p & 0xFFu);
                dst[3] = static_cast<u8>((p >> 24) & 0xFFu);
                dst += 4;
            }
        }
        GUI::Painter painter(*this);
        painter.blit({ 0, 0 }, *m_bitmap, m_bitmap->rect(), 1.0f, false);
        // the text: the Rust side laid it out and recorded the runs, this window draws them with the desktop's font
        draw_recorded_text(painter);
    }

    virtual void resize_event(GUI::ResizeEvent& event) override
    {
        auto s = event.size();
        ensure_surface(s.width(), s.height());
        if (g_host && g_host->resize)
            g_host->resize(g_ctx, s.width(), s.height());
        update();
    }

    virtual void mousemove_event(GUI::MouseEvent& event) override
    {
        if (g_host && g_host->pointer)
            g_host->pointer(g_ctx, 0, event.x(), event.y(), buttons_of(event.buttons()), mods_of(static_cast<u8>(event.modifiers())));
    }

    virtual void mousedown_event(GUI::MouseEvent& event) override
    {
        if (g_host && g_host->pointer)
            g_host->pointer(g_ctx, 1, event.x(), event.y(), buttons_of(event.buttons()), mods_of(static_cast<u8>(event.modifiers())));
    }

    virtual void mouseup_event(GUI::MouseEvent& event) override
    {
        if (g_host && g_host->pointer)
            g_host->pointer(g_ctx, 2, event.x(), event.y(), buttons_of(event.buttons()), mods_of(static_cast<u8>(event.modifiers())));
    }

    virtual void leave_event(Core::Event&) override
    {
        if (g_host && g_host->pointer)
            g_host->pointer(g_ctx, 3, 0, 0, 0, 0);
    }

    virtual void mousewheel_event(GUI::MouseEvent& event) override
    {
        if (g_host && g_host->wheel)
            g_host->wheel(g_ctx, event.wheel_delta_x(), event.wheel_delta_y(), event.x(), event.y(), mods_of(static_cast<u8>(event.modifiers())));
    }

    virtual void keydown_event(GUI::KeyEvent& event) override
    {
        if (!(g_host && g_host->key))
            return;
        // A host that asked for them (ccgui_set_extended_keys) also gets the keys that have no ASCII code, as codes
        // above 0xff, Delete apart from Backspace, and Ctrl+letter as the letter. The CadCraft-only window does not
        // ask, and sees exactly what it saw before.
        if (g_extended_keys) {
            int ext = 0;
            switch (event.key()) {
            case Key_Left: ext = 0x101; break;
            case Key_Right: ext = 0x102; break;
            case Key_Home: ext = 0x103; break;
            case Key_End: ext = 0x104; break;
            case Key_PageUp: ext = 0x105; break;
            case Key_PageDown: ext = 0x106; break;
            case Key_Delete: ext = 0x107; break;
            case Key_Insert: ext = 0x108; break;
            case Key_F1: ext = 0x111; break;
            case Key_F2: ext = 0x112; break;
            case Key_F3: ext = 0x113; break;
            case Key_F4: ext = 0x114; break;
            case Key_F5: ext = 0x115; break;
            case Key_F6: ext = 0x116; break;
            case Key_F7: ext = 0x117; break;
            case Key_F8: ext = 0x118; break;
            case Key_F9: ext = 0x119; break;
            case Key_F10: ext = 0x11a; break;
            case Key_F11: ext = 0x11b; break;
            case Key_F12: ext = 0x11c; break;
            default: break;
            }
            if (!ext && (event.modifiers() & Mod_Ctrl) && event.key() >= Key_A && event.key() <= Key_Z)
                ext = 'a' + (static_cast<int>(event.key()) - static_cast<int>(Key_A));
            if (ext) {
                g_host->key(g_ctx, ext, mods_of(static_cast<u8>(event.modifiers())));
                return;
            }
        }
        // The Rust side speaks ASCII, so translate here where the enum is: the key's code point when it has one
        // (letters, digits, punctuation - shift already applied), else the few control keys the command line needs.
        // Passing `KeyCode` as an int was a bug: its ordinals are not ASCII (L is not 0x4c), so every typed command
        // arrived as the wrong letters.
        int key = 0;
        if (auto cp = event.code_point(); cp != 0 && cp < 0x80)
            key = static_cast<int>(cp);
        else
            switch (event.key()) {
            case Key_Escape:
                key = 0x1b;
                break;
            case Key_Return:
                key = '\n';
                break;
            case Key_Tab:
                key = '\t';
                break;
            case Key_Backspace:
                key = 0x7f;
                break;
            case Key_Delete:
                key = 0x7f;
                break;
            // The command line's suggestion list needs the arrows; the Rust side names these two codes
            // (`KEY_UP`/`KEY_DOWN` in apps/cadcraft-serenity/src/session.rs), because SerenityOS's KeyCode ordinals
            // mean nothing across a process boundary and are not ASCII either.
            case Key_Up:
                key = 0x10;
                break;
            case Key_Down:
                key = 0x11;
                break;
            default:
                return; // a key the window has no use for (function keys) - do not invent an ASCII one
            }
        g_host->key(g_ctx, key, mods_of(static_cast<u8>(event.modifiers())));
    }

private:
    void ensure_surface(int width, int height)
    {
        if (width <= 0 || height <= 0)
            return;
        if (m_bitmap && m_bitmap->width() == width && m_bitmap->height() == height)
            return;
        auto pixels = static_cast<size_t>(width) * static_cast<size_t>(height);
        if (pixels > 8192u * 8192u)
            return;
        if (m_pixels.try_ensure_capacity(pixels).is_error())
            return;
        m_pixels.resize(pixels);
        auto bitmap = Gfx::Bitmap::create(Gfx::BitmapFormat::RGBA8888, { width, height });
        if (bitmap.is_error()) {
            m_bitmap = nullptr;
            return;
        }
        m_bitmap = bitmap.release_value();
    }

    Vector<u32> m_pixels;
    RefPtr<Gfx::Bitmap> m_bitmap;
};

/// Set once `GUI::Application` exists: before that the font database has no default query, and `default_font()` VERIFYs
/// (measured: SIGILL from FontDatabase::default_font in `--shot`).
static bool s_gui_ready = false;

extern "C" void ccgui_set_icon(u32 const* pixels, int width, int height)
{
    if (!g_window || !pixels || width <= 0 || height <= 0)
        return;
    auto bitmap = Gfx::Bitmap::create(Gfx::BitmapFormat::RGBA8888, { width, height });
    if (bitmap.is_error())
        return;
    auto bmp = bitmap.release_value();
    // the same 0xAARRGGBB -> RGBA8888 conversion the canvas does, so the icon is the pixels Rust drew
    for (int y = 0; y < height; ++y) {
        u8* dst = bmp->scanline_u8(y);
        u32 const* src = pixels + static_cast<size_t>(y) * static_cast<size_t>(width);
        for (int x = 0; x < width; ++x) {
            u32 p = src[x];
            dst[0] = static_cast<u8>((p >> 16) & 0xFFu);
            dst[1] = static_cast<u8>((p >> 8) & 0xFFu);
            dst[2] = static_cast<u8>(p & 0xFFu);
            dst[3] = static_cast<u8>((p >> 24) & 0xFFu);
            dst += 4;
        }
    }
    // the window keeps the icon: the title bar draws it, and WindowServer puts the same bitmap on the taskbar button.
    // Two sizes are given (32 then 16); LibGUI keeps the last one it is handed, so the *smaller* is set last only if the
    // title bar asked for it - it does, at 16x16, which is why 16 comes second.
    g_window->set_icon(bmp.ptr());
    g_icon = move(bmp);
}

extern "C" int ccgui_run(struct CcGuiHost const* host, void* ctx, char const* title, int width, int height)
{
    if (!host || !host->paint)
        return 2;
    if (width <= 0 || height <= 0)
        return 2;
    g_host = host;
    g_ctx = ctx;

    char const* argv[] = { "cadcraft-serenity", nullptr };
    Main::Arguments arguments;
    arguments.argc = 1;
    arguments.argv = const_cast<char**>(argv);

    auto application = GUI::Application::create(arguments);
    if (!application.is_error())
        s_gui_ready = true;
    if (application.is_error()) {
        dbgln("ccgui: GUI::Application::create failed: {}", application.error());
        return 1;
    }

    g_application = application.value();
    auto window = GUI::Window::construct();
    window->set_title(ByteString { StringView { title ? title : "CadCraft", title ? strlen(title) : 8 } });
    // Never ask for more than the desktop: a window wider than the screen is placed partly off it, and then the
    // drawing looks cropped even though the view is fitted (measured at 1200x800 on a 1024x768 desktop).
    auto desktop = GUI::Desktop::the().rect();
    // leave room for the taskbar at the bottom (24 px) and a margin, or the window's own status strip ends up
    // behind it - measured with a 728 px window on a 768 px desktop
    auto w = min(width > 0 ? width : 800, desktop.width() - 16);
    auto h = min(height > 0 ? height : 600, desktop.height() - 24 - 24);
    window->resize(w, h);
    // the title bar lives inside the rect, but the frame decoration does not: 20 px of headroom keeps it visible
    window->set_rect({ desktop.x() + (desktop.width() - w) / 2, desktop.y() + 20, w, h });
    window->set_main_widget<Canvas>();
    auto main_widget = window->main_widget();
    if (!main_widget)
        return 1;
    g_canvas = main_widget;
    g_window = window.ptr();
    main_widget->set_focus(true);
    window->show();
    // come to the front: a drawing window that opens behind the terminal and silently drops typed commands is
    // useless (measured: keys went to the Terminal until it was clicked; this LibGUI has no "activate" call, but
    // raising the window makes WindowServer give it the keyboard)
    window->move_to_front();
    int code = application.value()->exec();
    g_application = nullptr;
    g_canvas = nullptr;
    g_window = nullptr;
    g_host = nullptr;
    g_ctx = nullptr;
    return code;
}

extern "C" void ccgui_invalidate(void)
{
    if (g_canvas)
        g_canvas->update();
}

/* The window's own font: Katica, the desktop's face, at the run's pixel size. Called per run, which is a handful per
 * frame, and the font database caches by (family, size, weight). */
/// The font for a run, or null when the database cannot answer - which is what a process without a GUI has: the default
/// font query comes from WindowServer's configuration, and `default_font()` VERIFYs when it is empty (measured: SIGILL
/// from FontDatabase::default_font through ak_verification_failed in `--shot`).
static Gfx::Font const* run_font(float size, bool bold)
{
    // point size from pixels, the desktop's own face (Katica), weight 400 or 700: the database caches per query
    auto points = max(1.0f, size * 0.75f);
    auto weight = bold ? 700u : 400u;
    // an inexact size match, because the chrome asks for arbitrary pixel sizes and the faces are 8/10/12 pt
    static auto const family = MUST(FlyString::from_utf8("Katica"sv));
    if (auto font = Gfx::FontDatabase::the().get(family, points, weight, 0, 0, Gfx::Font::AllowInexactSizeMatch::Yes); font)
        return font.ptr();
    // no Katica: the desktop's default face, which needs a GUI (see s_gui_ready)
    if (!s_gui_ready)
        return nullptr;
    return bold ? &Gfx::FontDatabase::default_font().bold_variant() : &Gfx::FontDatabase::default_font();
}

extern "C" bool ccgui_gui_ready()
{
    return s_gui_ready;
}

extern "C" float ccgui_text_width(char const* text, unsigned long len, float size, int bold)
{
    if (!text)
        return 0.0f;
    auto const* font = run_font(size, bold != 0);
    if (!font)
        return 0.0f;
    return static_cast<float>(font->width(StringView { text, len }));
}

/* Implemented in Rust (crates/serenity-gui/src/ffi.rs): the runs its last paint recorded, and dropping them. */
#ifndef CCGUI_NO_TEXT_RUNS
extern "C" unsigned long ccgui_text_runs(CcTextRun* out, unsigned long cap);
extern "C" void ccgui_text_runs_clear(void);

/* Draw the runs the Rust paint recorded, in this window's own font. Called right after the pixels are blitted, so the
 * two passes land on the same frame; the run's own clip is not consulted because chrome text never sits under one. */
static void draw_recorded_text(GUI::Painter& painter)
{
    // A chrome frame records a few dozen runs; the cap is there so a bug cannot fill the stack.
    constexpr unsigned long CAP = 1024;
    Array<CcTextRun, CAP> runs;
    unsigned long count = ccgui_text_runs(nullptr, 0);
    if (count == 0)
        return;
    count = min(count, CAP);
    count = ccgui_text_runs(runs.data(), count);
    for (unsigned long i = 0; i < count; ++i) {
        auto const& run = runs[i];
        auto const* font_ptr = run_font(run.size, run.bold != 0);
        if (!font_ptr)
            continue;
        auto const& font = *font_ptr;
        auto text = StringView { run.text, run.len };
        // every run carries its own clip: a label from the drawing must not paint over the docks
        if (run.clip_w > 0 && run.clip_h > 0)
            painter.add_clip_rect({ run.clip_x, run.clip_y, run.clip_w, run.clip_h });
        auto const& metrics = font.pixel_metrics();
        // The Rust side passes the top left of the glyph box (its text uses alignment (0, 3)), so the box starts at y
        // and the painter aligns top left - no ascent offset.
        auto const height = static_cast<float>(metrics.ascent + metrics.descent) + 2.0f;
        auto const box = Gfx::FloatRect { run.x, run.y, static_cast<float>(font.width(text)) + 2.0f, height };
        if (run.rot != 0.0f) {
            // a rotated run turns about its own top left; the drawing's rotation is counter-clockwise in model space
            // and the screen's y grows down, so the sign flips here
            painter.draw_text(box, text, font, Gfx::TextAlignment::TopLeft, Gfx::Color::from_rgb(run.rgb), Gfx::TextElision::None, Gfx::TextWrapping::DontWrap, -run.rot);
        } else {
            painter.draw_text(box.to_rounded<int>(), text, font, Gfx::TextAlignment::TopLeft, Gfx::Color::from_rgb(run.rgb));
        }
        painter.clear_clip_rect();
    }
    ccgui_text_runs_clear();
}
#else
/* A host that draws all its text itself (the egui interface) is built without the text-run painter, and so
 * without the rotated draw_text overload that an unpatched LibGfx does not have. */
static void draw_recorded_text(GUI::Painter&) { }
#endif

extern "C" int ccgui_open_file(char const* title, char const* start_dir, char const* extensions, char* out, int cap)
{
    if (!out || cap <= 1)
        return 0;

    // The picker is the desktop's own: a modal window from LibGUI, with places, a path bar and the icon grid the rest of
    // the system uses. Blocking on the same event loop is what every SerenityOS app does for File > Open.
    Vector<GUI::FileTypeFilter> filters;
    if (extensions && *extensions) {
        Vector<ByteString> patterns;
        for (auto const& part : StringView { extensions, strlen(extensions) }.split_view(','))
            patterns.append(ByteString { part.trim_whitespace() });
        filters.append(GUI::FileTypeFilter { "Drawings", move(patterns) });
        filters.append(GUI::FileTypeFilter::all_files());
    }

    // two different types on the two sides of the ?: (a C string and a ByteString), so name the view explicitly
    auto home = Core::StandardPaths::home_directory(); // kept: a view of the temporary dangled
    StringView start = home;
    if (start_dir && *start_dir)
        start = StringView { start_dir, strlen(start_dir) };
    auto chosen = GUI::FilePicker::get_open_filepath(g_window, ByteString { title ? title : "Open" }, start, false,
        GUI::Dialog::ScreenPosition::CenterWithinParent, filters.is_empty() ? Optional<Vector<GUI::FileTypeFilter>> {} : filters);
    if (!chosen.has_value())
        return 0;

    auto path = chosen.value();
    auto text = path.view();
    if (static_cast<int>(text.length()) >= cap)
        text = text.substring_view(0, static_cast<size_t>(cap) - 1);
    memcpy(out, text.characters_without_null_termination(), text.length());
    out[text.length()] = '\0';
    // the picker had focus; this window has to take it back or the canvas stops getting keys
    if (g_window)
        g_window->move_to_front();
    return 1;
}

extern "C" int ccgui_save_file(char const* title, char const* start_dir, char const* default_name, char* out, int cap)
{
    if (!out || cap <= 1)
        return 0;
    auto home = Core::StandardPaths::home_directory(); // kept: a view of the temporary dangled
    StringView start = home;
    if (start_dir && *start_dir)
        start = StringView { start_dir, strlen(start_dir) };
    // the picker builds the name as "<base>.<extension>" and preselects the base, so split the seed we were given
    StringView seed = "drawing.dwg"sv;
    if (default_name && *default_name)
        seed = StringView { default_name, strlen(default_name) };
    auto base = seed;
    auto extension = "dwg"sv;
    for (size_t i = seed.length(); i > 0; --i) {
        if (seed[i - 1] == '.') {
            base = seed.substring_view(0, i - 1);
            extension = seed.substring_view(i);
            break;
        }
    }
    auto chosen = GUI::FilePicker::get_save_filepath(g_window, base, extension, start);
    if (!chosen.has_value())
        return 0;
    auto text = chosen.value().view();
    if (static_cast<int>(text.length()) >= cap)
        text = text.substring_view(0, static_cast<size_t>(cap) - 1);
    memcpy(out, text.characters_without_null_termination(), text.length());
    out[text.length()] = '\0';
    if (g_window)
        g_window->move_to_front();
    return 1;
}

extern "C" void ccgui_request_quit(void)
{
    // The application object owns the event loop: quitting it makes `exec()` return, which is how the app exits
    // (a menu's Quit must not call exit(), or the engine would not get to finish anything it started).
    if (g_application)
        g_application->quit(0);
}

extern "C" void ccgui_window_size(int* width, int* height)
{
    if (width)
        *width = g_canvas ? g_canvas->width() : 0;
    if (height)
        *height = g_canvas ? g_canvas->height() : 0;
}

extern "C" void ccgui_set_extended_keys(int on)
{
    g_extended_keys = on != 0;
}

extern "C" void ccgui_clipboard_set(char const* text, unsigned long len)
{
    if (!s_gui_ready || !text)
        return;
    GUI::Clipboard::the().set_plain_text(StringView { text, len });
}

extern "C" int ccgui_clipboard_get(char* out, int cap)
{
    if (!s_gui_ready || !out || cap <= 0)
        return 0;
    auto data = GUI::Clipboard::the().fetch_data_and_type();
    if (!data.mime_type.starts_with("text/"sv))
        return 0;
    auto n = min(static_cast<size_t>(cap), data.data.size());
    memcpy(out, data.data.data(), n);
    return static_cast<int>(n);
}
