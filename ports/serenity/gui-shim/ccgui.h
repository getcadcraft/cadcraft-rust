/* ccgui.h — the C ABI between the Rust core and SerenityOS's LibGUI.
 *
 * The Rust side owns everything that decides what a frame looks like (view transform, geometry,
 * raster). This shim owns the window: it creates a GUI::Application + GUI::Window, keeps one
 * Gfx::Bitmap the size of the widget, asks Rust to paint into a pixel buffer at each paint, copies
 * it into the bitmap and blits it, and forwards pointer/key/resize events to Rust as plain ints.
 *
 * Nothing here interprets CAD data; that keeps the C++ half at a few hundred lines and the Rust
 * half testable on the host.
 */
#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Pixel layout Rust must write: 0xAARRGGBB in a uint32_t, row-major, exactly width*height entries.
 * (The shim swizzles into Serenity's RGBA8888 bitmap; one copy per frame.) */
struct CcGuiHost {
    /* Fill `pixels` (width*height) with the frame. Called on every paint. */
    void (*paint)(void* ctx, uint32_t* pixels, int width, int height);
    /* kind: 0 = move, 1 = down, 2 = up, 3 = leave. buttons: bit0 primary, bit1 secondary, bit2 middle.
     * mods: bit0 shift, bit1 ctrl, bit2 alt, bit3 super. */
    void (*pointer)(void* ctx, int kind, int x, int y, int buttons, int mods);
    /* wheel: delta_x/delta_y in "notches" (positive = right/down). */
    void (*wheel)(void* ctx, int delta_x, int delta_y, int x, int y, int mods);
    /* key: the SerenityOS Key code (LibGUI/Key.h), or 0 for a key this shim does not map. */
    void (*key)(void* ctx, int key, int mods);
    void (*resize)(void* ctx, int width, int height);
    /* The window is going away; the caller must return from ccgui_run. */
    void (*close)(void* ctx);
};

/* One text run the Rust side recorded during its last paint. `text` is UTF-8 and points into the caller's buffer. */
struct CcTextRun {
    float x;
    float y;
    float size;
    float rot;
    int align;
    int bold;
    unsigned int rgb;
    unsigned char const* text;
    unsigned long len;
    /* the clip rectangle the run must stay inside, or all zeroes for none */
    int clip_x;
    int clip_y;
    int clip_w;
    int clip_h;
};

/* How wide the OS font draws `text` at `size` pixels: the window's own metric, so the Rust layout and this painter
 * cannot disagree about how much room a string needs. */
float ccgui_text_width(char const* text, unsigned long len, float size, int bold);

/* The platform's file picker (GUI::FilePicker), modal in this window. Returns 1 and writes the chosen path into `out`
 * (NUL-terminated, at most `cap` bytes) when the user picked a drawing, 0 when they cancelled. `start_dir` may be empty
 * for the home directory; `extensions` is a comma-separated list like ".dxf,.dwg,.json" or empty for all files. */
int ccgui_open_file(char const* title, char const* start_dir, char const* extensions, char* out, int cap);

/* The platform's save dialog (GUI::FilePicker in Save mode). Returns 1 and writes the chosen path into `out` when the
 * user picked one, 0 when they cancelled. `default_name` seeds the file name field. */
int ccgui_save_file(char const* title, char const* start_dir, char const* default_name, char* out, int cap);

/* Ask the window to close (a menu's "Quit"): the shim quits the event loop, so ccgui_run returns and the app exits. */
void ccgui_request_quit(void);

/* Runs the window on the calling thread until it is closed. Returns 0 on a clean exit, non-zero
 * if the application could not be created (no WindowServer, etc.). `title` is a NUL-terminated
 * UTF-8 string. */
int ccgui_run(struct CcGuiHost const* host, void* ctx, char const* title, int width, int height);

/* True once the GUI exists: before that the font database has no default face, and asking for one aborts. */
bool ccgui_gui_ready(void);

/* Ask for the next frame to be painted (call from Rust when the view changed). Safe to call from
 * the paint callback. */
void ccgui_invalidate(void);

/* The window size in pixels, or 0 if the window is not up yet. */
void ccgui_window_size(int* width, int* height);

/* For a host that draws its own text fields (the egui interface): also forward the keys without an ASCII code as
 * 0x101 Left, 0x102 Right, 0x103 Home, 0x104 End, 0x105 PageUp, 0x106 PageDown, 0x107 Delete (apart from Backspace),
 * 0x108 Insert, 0x111..0x11c F1..F12, and Ctrl+letter as the lower-case letter. Off by default. */
void ccgui_set_extended_keys(int on);
/* The desktop clipboard, plain text (UTF-8, not NUL-terminated). `get` writes at most `cap` bytes and returns how many. */
void ccgui_clipboard_set(char const* text, unsigned long len);
int ccgui_clipboard_get(char* out, int cap);
#ifdef __cplusplus
}
#endif
