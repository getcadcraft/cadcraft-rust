//! The C ABI to `ports/serenity/gui-shim/ccgui.cpp`.
//!
//! The shim owns the LibGUI window and calls these function pointers; this module is the only `unsafe` in the
//! crate and only exists for the target. The contract with the C++ side is in `ports/serenity/gui-shim/ccgui.h`
//! and the two structs are field-for-field in the same order — change one, change the other.

#![allow(unsafe_code)]

use core::ffi::{c_char, c_void};
use std::ffi::CString;

use crate::{App, Ui};

/// The context pointer the shim holds: a type-erased app. The callbacks below are monomorphic (an `extern "C" fn`
/// cannot be generic), so the app lives behind one `Box<dyn App>` and every event goes through the vtable.
struct Erased {
    app: Box<dyn App>,
}

/// One recorded text run, as the shim reads it. `text` points into the run buffer, which lives until the shim clears
/// it, so the shim must draw (or copy) before the next paint.
#[repr(C)]
pub struct CcTextRun {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub rot: f32,
    /// the alignment enum `TextRun::alignment` produces
    pub align: i32,
    pub bold: i32,
    pub rgb: u32,
    pub text: *const u8,
    pub len: usize,
    /// the clip rectangle, or all zeroes for none
    pub clip_x: i32,
    pub clip_y: i32,
    pub clip_w: i32,
    pub clip_h: i32,
}

/// Fill `out` with up to `cap` runs and return how many the last paint recorded. The shim calls it twice: once with a
/// null buffer to size, once to fill. The runs are not cleared, so a second pass over the same frame is cheap.
///
/// # Safety
/// `out` must point to `cap` writable `CcTextRun`s, or be null.
#[cfg(target_os = "serenity")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ccgui_text_runs(out: *mut CcTextRun, cap: usize) -> usize {
    crate::text::with_runs(|runs| {
        if !out.is_null() {
            for (i, run) in runs.iter().take(cap).enumerate() {
                // SAFETY: the caller promised `cap` writable entries (see the header).
                unsafe {
                    out.add(i).write(CcTextRun {
                        x: run.x as f32,
                        y: run.y as f32,
                        size: run.size as f32,
                        rot: run.rot as f32,
                        align: i32::from(run.alignment()),
                        bold: i32::from(run.bold),
                        rgb: run.rgb,
                        text: run.text.as_ptr(),
                        len: run.text.len(),
                        clip_x: run.clip.map_or(0, |c| c.0 as i32),
                        clip_y: run.clip.map_or(0, |c| c.1 as i32),
                        clip_w: run.clip.map_or(0, |c| c.2 as i32),
                        clip_h: run.clip.map_or(0, |c| c.3 as i32),
                    });
                }
            }
        }
        runs.len()
    })
}

/// Drop the runs the last paint recorded, once the shim has drawn them.
#[cfg(target_os = "serenity")]
#[unsafe(no_mangle)]
pub extern "C" fn ccgui_text_runs_clear() {
    let _ = crate::text::take();
}

/// Must match `struct CcGuiHost` in `ccgui.h`.
#[repr(C)]
pub struct Host {
    paint: Option<extern "C" fn(*mut c_void, *mut u32, i32, i32)>,
    pointer: Option<extern "C" fn(*mut c_void, i32, i32, i32, i32, i32)>,
    wheel: Option<extern "C" fn(*mut c_void, i32, i32, i32, i32, i32)>,
    key: Option<extern "C" fn(*mut c_void, i32, i32)>,
    resize: Option<extern "C" fn(*mut c_void, i32, i32)>,
    close: Option<extern "C" fn(*mut c_void)>,
}

unsafe extern "C" {
    fn ccgui_run(host: *const Host, ctx: *mut c_void, title: *const c_char, width: i32, height: i32) -> i32;
    fn ccgui_invalidate();
    fn ccgui_request_quit();
    /// The platform's file picker: 1 and a path in `out`, or 0 when the user cancelled.
    fn ccgui_save_file(title: *const c_char, start_dir: *const c_char, default_name: *const c_char, out: *mut c_char, cap: i32) -> i32;
    fn ccgui_open_file(title: *const c_char, start_dir: *const c_char, extensions: *const c_char, out: *mut c_char, cap: i32) -> i32;
    /// How wide the OS's own font draws `text`: the target's metrics, so a layout computed here fits the text the
    /// window draws.
    fn ccgui_text_width(text: *const c_char, len: usize, size: f32, bold: i32) -> f32;
    fn ccgui_gui_ready() -> bool;
    /// Give the window its icon (`SER136`): `0xAARRGGBB` pixels, `w` by `h`. Called once, after the window exists.
    fn ccgui_set_icon(pixels: *const u32, w: i32, h: i32);
}

/// Set the running window's icon from [`crate::appicon`]'s pixels: the title bar draws it, and WindowServer puts the
/// same bitmap on the taskbar button. A no-op where there is no window (the host, a bare render).
pub fn set_window_icon() {
    #[cfg(target_os = "serenity")]
    {
        if !gui_ready() {
            return;
        }
        // two sizes, as the system's own icons ship: 16 for the title bar and the taskbar, 32 for the window list
        for size in [32usize, 16] {
            let px = crate::appicon::pixels(size);
            // SAFETY: `px` is a `size * size` pixel buffer that outlives the call, and the shim copies it before returning.
            unsafe { ccgui_set_icon(px.as_ptr(), size as i32, size as i32) };
        }
    }
    #[cfg(not(target_os = "serenity"))]
    {
        // the host has no window to dress; the pixels are still built by the same code, so a test can check them
        let _ = crate::appicon::pixels(16);
    }
}

/// True once the platform's GUI exists (on the target: when `ccgui_run` has made its Application). Text measured before
/// that would ask a font database with no default face, which asserts, so the bitmap metrics answer instead.
pub fn gui_ready() -> bool {
    #[cfg(target_os = "serenity")]
    {
        // SAFETY: the shim's flag is a plain bool, written once before any window exists.
        unsafe { ccgui_gui_ready() }
    }
    #[cfg(not(target_os = "serenity"))]
    {
        false
    }
}

/// The OS font's width of `text` at `size`, or 0 when the window cannot answer (the caller falls back to the bitmap
/// face's metric rather than guessing).
pub fn text_width(text: &str, size: f64, bold: bool) -> f64 {
    let mut bytes = text.as_bytes().to_vec();
    for b in &mut bytes {
        if *b == 0 {
            *b = b'?';
        }
    }
    // SAFETY: the pointer and length describe a valid slice for the call; the shim does not retain either.
    let w = unsafe { ccgui_text_width(bytes.as_ptr().cast::<c_char>(), bytes.len(), size as f32, i32::from(bold)) };
    f64::from(w)
}

/// Ask the window for a drawing to open, with the platform's file picker. `None` when the user cancelled.
pub fn open_file_dialog(title: &str, start_dir: &str) -> Option<String> {
    open_file_dialog_with(title, start_dir, ".dxf,.dwg,.json")
}

/// The same picker with a file-type filter of the caller's (`SER146`: pictures). Comma-separated extensions, as the
/// shim's filter takes them (".png,.jpg,.jpeg").
pub fn open_file_dialog_with(title: &str, start_dir: &str, extensions: &str) -> Option<String> {
    let c_title = CString::new(title).unwrap_or_default();
    let c_start = CString::new(start_dir).unwrap_or_default();
    let c_ext = CString::new(extensions).unwrap_or_default();
    let mut buf = [0u8; 4096];
    // SAFETY: every pointer is valid for the call, the buffer is ours and `cap` describes it; the shim copies at most
    // `cap - 1` bytes and NUL-terminates.
    let ok =
        unsafe { ccgui_open_file(c_title.as_ptr(), c_start.as_ptr(), c_ext.as_ptr(), buf.as_mut_ptr().cast::<c_char>(), buf.len() as i32) };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..len]).to_string())
}

/// Ask the window where to save, with the platform's save dialog. `None` when the user cancelled.
pub fn save_file_dialog(title: &str, start_dir: &str, default_name: &str) -> Option<String> {
    let c_title = CString::new(title).unwrap_or_default();
    let c_start = CString::new(start_dir).unwrap_or_default();
    let c_name = CString::new(default_name).unwrap_or_default();
    let mut buf = [0u8; 4096];
    // SAFETY: all pointers are valid for the call and the buffer is ours; the shim copies at most cap-1 bytes.
    let ok = unsafe {
        ccgui_save_file(c_title.as_ptr(), c_start.as_ptr(), c_name.as_ptr(), buf.as_mut_ptr().cast::<c_char>(), buf.len() as i32)
    };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..len]).to_string())
}

/// Ask the window to close (a menu's "Quit"). On the host this does nothing: there is no window to close.
pub fn request_quit() {
    #[cfg(target_os = "serenity")]
    // SAFETY: the shim's quit hook only touches its own application object, and it is a no-op before the window exists.
    unsafe {
        ccgui_request_quit();
    }
}

/// Open the window and run the event loop on this thread until it closes. `title` is UTF-8 (NUL bytes are
/// replaced, the window title is not a place a NUL can be written anyway).
pub fn run(ui: Ui, title: &str, width: i32, height: i32) -> i32 {
    run_app(ui, title, width, height)
}

/// The same window, driving anything that implements [`App`].
///
/// The app (rung 5: a window with the engine behind it) needs the events, not just the raster: it has to feed keys
/// to the command line and remember where the pointer is in world coordinates. The shim only knows one context
/// pointer, so the caller hands over whatever it owns and this module keeps the C ABI in one place.
pub fn run_app<A: App + 'static>(app: A, title: &str, width: i32, height: i32) -> i32 {
    let mut app = Erased { app: Box::new(app) };
    let ctx = (&raw mut app).cast::<c_void>();
    let host = Host {
        paint: Some(on_paint),
        pointer: Some(on_pointer),
        wheel: Some(on_wheel),
        key: Some(on_key),
        resize: Some(on_resize),
        close: Some(on_close),
    };
    let mut title_bytes = title.as_bytes().to_vec();
    for b in &mut title_bytes {
        if *b == 0 {
            *b = b'?';
        }
    }
    title_bytes.push(0);
    let code = unsafe { ccgui_run(&host, ctx, title_bytes.as_ptr().cast::<c_char>(), width, height) };
    code
}

/// Ask the window for a repaint (e.g. after a command changed the drawing).
pub fn invalidate() {
    unsafe { ccgui_invalidate() };
}

extern "C" fn on_paint(ctx: *mut c_void, pixels: *mut u32, width: i32, height: i32) {
    if ctx.is_null() || pixels.is_null() || width <= 0 || height <= 0 {
        return;
    }
    let e = unsafe { &mut *ctx.cast::<Erased>() };
    let len = (width as usize).saturating_mul(height as usize);
    // SAFETY: the shim allocates exactly width*height u32s and only calls this during its paint handler.
    let buffer = unsafe { core::slice::from_raw_parts_mut(pixels, len) };
    e.app.paint(buffer, width as usize, height as usize);
}

extern "C" fn on_pointer(ctx: *mut c_void, kind: i32, x: i32, y: i32, buttons: i32, mods: i32) {
    POINTER_MODS.store(mods, core::sync::atomic::Ordering::Relaxed);
    if ctx.is_null() {
        return;
    }
    let e = unsafe { &mut *ctx.cast::<Erased>() };
    e.app.pointer(kind, f64::from(x), f64::from(y), buttons);
}

extern "C" fn on_wheel(ctx: *mut c_void, dx: i32, dy: i32, x: i32, y: i32, _mods: i32) {
    if ctx.is_null() {
        return;
    }
    let e = unsafe { &mut *ctx.cast::<Erased>() };
    e.app.wheel(dx, dy, f64::from(x), f64::from(y));
}

extern "C" fn on_key(ctx: *mut c_void, key: i32, mods: i32) {
    if ctx.is_null() {
        return;
    }
    let e = unsafe { &mut *ctx.cast::<Erased>() };
    e.app.key(key, mods);
    invalidate();
}

extern "C" fn on_resize(ctx: *mut c_void, width: i32, height: i32) {
    if ctx.is_null() || width <= 0 || height <= 0 {
        return;
    }
    let e = unsafe { &mut *ctx.cast::<Erased>() };
    e.app.resize(width as usize, height as usize);
    invalidate();
}

extern "C" fn on_close(_ctx: *mut c_void) {}

static POINTER_MODS: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(0);

/// The modifier keys held at the last pointer event (1 shift, 2 ctrl, 4 alt, 8 super). [`App::pointer`] does not
/// carry them; a host that needs them (shift-click, ctrl-drag) reads them here from inside `pointer`.
pub fn pointer_mods() -> i32 {
    POINTER_MODS.load(core::sync::atomic::Ordering::Relaxed)
}

#[cfg(target_os = "serenity")]
unsafe extern "C" {
    fn ccgui_set_extended_keys(on: i32);
    fn ccgui_clipboard_set(text: *const c_char, len: usize);
    fn ccgui_clipboard_get(out: *mut c_char, cap: i32) -> i32;
}

/// Ask the shim for the keys that have no ASCII code (see `ccgui.h`). Off by default; the CadCraft-only window
/// leaves it off.
pub fn set_extended_keys(on: bool) {
    #[cfg(target_os = "serenity")]
    // SAFETY: sets one flag in the shim.
    unsafe {
        ccgui_set_extended_keys(i32::from(on));
    }
    #[cfg(not(target_os = "serenity"))]
    let _ = on;
}

/// Put plain text on the desktop clipboard (nothing happens before the window exists).
pub fn clipboard_set(text: &str) {
    #[cfg(target_os = "serenity")]
    // SAFETY: the shim copies `len` bytes out of `text` before it returns.
    unsafe {
        ccgui_clipboard_set(text.as_ptr().cast::<c_char>(), text.len());
    }
    #[cfg(not(target_os = "serenity"))]
    let _ = text;
}

/// The desktop clipboard's plain text, if it holds any (at most 1 MiB is read).
pub fn clipboard_get() -> Option<String> {
    #[cfg(target_os = "serenity")]
    {
        let mut buf = vec![0u8; 1 << 20];
        // SAFETY: the shim writes at most `cap` bytes into `buf` and returns how many.
        let n = unsafe { ccgui_clipboard_get(buf.as_mut_ptr().cast::<c_char>(), buf.len() as i32) };
        if n <= 0 {
            return None;
        }
        buf.truncate(n as usize);
        Some(String::from_utf8_lossy(&buf).into_owned())
    }
    #[cfg(not(target_os = "serenity"))]
    None
}
