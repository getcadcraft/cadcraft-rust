//! Text: measuring it, and either drawing it here or recording it for the window to draw.
//!
//! There are two ways text reaches the screen in this window, and the difference is not cosmetic:
//!
//! * **On the host** (and in every test) the raster draws glyphs from `crate::font`, a hand-written 5x7 face. That
//!   keeps `--shot` and the tests rendering the whole window without an OS, which is what the port's evidence is made
//!   of.
//! * **On SerenityOS** the runs are *recorded* and the window's own `Gfx::Painter` draws them with a real font
//!   (`Katica`, or `Liberation Sans` for bold), so the chrome gets proportional, hinted, anti-aliased glyphs and the
//!   OS's Unicode fallback - the same text the rest of the desktop uses.
//!
//! Both have to agree about how wide a string is, or a layout computed by one will not fit the other. [`width`] is
//! therefore the one entry point: it asks the OS on the target and the bitmap face everywhere else, and the painter
//! that draws a run is chosen to match.

/// One piece of text to draw: where, how big, how heavy, which way up, and what.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub rot: f64,
    pub mirror: bool,
    /// horizontal, vertical alignment, as the raster's `Frame::text` takes them
    pub align: (u8, u8),
    pub text: String,
    pub rgb: u32,
    pub bold: bool,
    /// the clip rectangle the run must be drawn inside, if any: the canvas band, for text that belongs to the drawing
    pub clip: Option<(i64, i64, i64, i64)>,
}

impl TextRun {
    /// What the OS's painter calls each alignment: 0 left, 1 centre, 2 right; 0 baseline, 1/3 top, 2 middle.
    pub fn alignment(&self) -> u8 {
        match (self.align.0, self.align.1) {
            (1, 1 | 3) => 1, // centre top
            (2, 1 | 3) => 2, // right top
            (1, 2) => 3,     // centre middle
            (2, 2) => 4,     // right middle
            (1, _) => 5,     // centre baseline
            (2, _) => 6,     // right baseline
            (_, 1 | 3) => 7, // left top
            (_, 2) => 8,     // left middle
            _ => 0,          // left baseline
        }
    }
}

/// Where the recorded runs live. On the target: a plain static behind a lock, because the window is single-threaded and
/// its ELF TLS is newer than the target spec we build against (a thread-local access is the prime suspect in the
/// `--shot` SIGILL). On the host: thread-locals, so the parallel test harness gets isolation per test.
#[cfg(not(target_os = "serenity"))]
mod runs {
    use super::TextRun;
    use std::cell::RefCell;

    thread_local! {
        static RUNS: RefCell<Vec<TextRun>> = const { RefCell::new(Vec::new()) };
    }
    pub fn with<R>(f: impl FnOnce(&mut Vec<TextRun>) -> R) -> R {
        RUNS.with(|r| f(&mut r.borrow_mut()))
    }
}

#[cfg(target_os = "serenity")]
mod runs {
    use super::TextRun;
    static RUNS: std::sync::Mutex<Vec<TextRun>> = std::sync::Mutex::new(Vec::new());
    pub fn with<R>(f: impl FnOnce(&mut Vec<TextRun>) -> R) -> R {
        let mut guard = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }
}

fn runs_with<R>(f: impl FnOnce(&mut Vec<TextRun>) -> R) -> R {
    runs::with(f)
}

/// Record a run instead of drawing it (the target's path).
pub fn push(run: TextRun) {
    runs_with(|runs| runs.push(run));
}

/// Hand the recorded runs to `f` without taking them: the window draws them from inside the closure, so the strings
/// it points at stay alive for as long as it needs them. This is why the FFI does not return a slice: the buffer is
/// thread-local and a returned reference could outlive it.
pub fn with_runs<R>(f: impl FnOnce(&[TextRun]) -> R) -> R {
    runs_with(|runs| f(runs))
}

/// Drop the recorded runs whose box intersects `rect`: text behind an opaque panel must not be drawn over it, and the
/// window draws its runs after the pixels, so the Rust side has to decide what is hidden *before* handing them over.
pub fn prune_intersecting(rect: (i64, i64, i64, i64)) {
    let (x, y, w, h) = rect;
    runs_with(|runs| {
        runs.retain(|run| {
            // a run is a point plus an estimate of its extent: the size is the glyph height, the width is unknown here
            let left = run.x;
            let top = run.y;
            let right = left + run.size * run.text.chars().count() as f64;
            let bottom = top + run.size;
            !(right >= x as f64 && left <= (x + w) as f64 && bottom >= y as f64 && top <= (y + h) as f64)
        });
    });
}

/// How many runs the last paint recorded.
pub fn count() -> usize {
    runs_with(|runs| runs.len())
}

/// Take the runs recorded since the last call, so the window can draw them and they cannot grow without bound.
pub fn take() -> Vec<TextRun> {
    runs_with(core::mem::take)
}

/// How wide `text` is at `size` pixels: the OS's own metric on SerenityOS, the bitmap face's everywhere else. This is
/// the single place a layout may measure text - measuring with one and drawing with the other is how the chrome's
/// labels ended up overlapping twice.
pub fn width(text: &str, size: f64, bold: bool) -> f64 {
    // the OS face answers only once a GUI exists: headless (`--shot`) measures with the bitmap face, and asking the
    // font database before that aborts the process (SER106/SER110)
    #[cfg(target_os = "serenity")]
    if crate::ffi::gui_ready() {
        let w = crate::ffi::text_width(text, size, bold);
        if w > 0.0 {
            return w;
        }
    }
    let _ = bold;
    crate::font::text_width(text, size)
}

/// A boolean that is per-thread on the host (test isolation) and a process-wide atomic on the target (no TLS).
#[cfg(not(target_os = "serenity"))]
mod flag {
    use std::cell::Cell;
    thread_local! {
        pub static RECORD: Cell<bool> = const { Cell::new(false) };
        pub static ROTATED: Cell<bool> = const { Cell::new(false) };
    }
}

#[cfg(target_os = "serenity")]
mod flag {
    pub static RECORD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    pub static ROTATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
}

fn get_flag(which: &str) -> bool {
    #[cfg(not(target_os = "serenity"))]
    return if which == "record" { flag::RECORD.with(|c| c.get()) } else { flag::ROTATED.with(|c| c.get()) };
    #[cfg(target_os = "serenity")]
    return if which == "record" {
        flag::RECORD.load(std::sync::atomic::Ordering::Relaxed)
    } else {
        flag::ROTATED.load(std::sync::atomic::Ordering::Relaxed)
    };
}

fn set_flag(which: &str, on: bool) {
    #[cfg(not(target_os = "serenity"))]
    if which == "record" {
        flag::RECORD.with(|c| c.set(on));
    } else {
        flag::ROTATED.with(|c| c.set(on));
    }
    #[cfg(target_os = "serenity")]
    if which == "record" {
        flag::RECORD.store(on, std::sync::atomic::Ordering::Relaxed);
    } else {
        flag::ROTATED.store(on, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Whether text is recorded for the window instead of drawn by the raster.
pub fn records_runs() -> bool {
    get_flag("record")
}

/// Whether rotated text goes through the window's painter, or stays on the bitmap face. The patched `Painter` can turn
/// a glyph (see ports/serenity/PAINTER-ROTATED-TEXT.md); a stock SerenityOS cannot, and then this is off.
pub fn records_rotated() -> bool {
    get_flag("rotated")
}

/// Record rotated text too, or leave it on the bitmap face.
pub fn set_recording_rotated(on: bool) {
    set_flag("rotated", on);
}

/// Record (true) or draw (false) text from here on. The target sets this once at startup; tests flip it around a frame.
pub fn set_recording(on: bool) {
    set_flag("record", on);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alignments_map_to_the_windows_own_enum() {
        let run = |align: (u8, u8)| TextRun {
            x: 0.0,
            y: 0.0,
            size: 10.0,
            rot: 0.0,
            mirror: false,
            align,
            text: String::new(),
            rgb: 0,
            bold: false,
            clip: None,
        };
        // the raster's default (0, 3) is "left, top"
        assert_eq!(run((0, 3)).alignment(), 7);
        assert_eq!(run((1, 1)).alignment(), 1);
        assert_eq!(run((2, 2)).alignment(), 4);
        assert_eq!(run((0, 0)).alignment(), 0);
    }

    #[test]
    fn recording_a_run_and_taking_it_leaves_nothing_behind() {
        // the target's run buffer is process-wide (SER157), so a test that ran before this one in the same binary may
        // have left runs behind; take them first, so the count below is about the run this test pushes
        let _ = take();
        push(TextRun {
            x: 1.0,
            y: 2.0,
            size: 10.0,
            rot: 0.0,
            mirror: false,
            align: (0, 3),
            text: "HELLO".into(),
            rgb: 0,
            bold: false,
            clip: None,
        });
        let runs = take();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "HELLO");
        assert!(take().is_empty(), "the runs were not cleared");
    }

    #[test]
    fn width_is_the_bitmap_faces_on_the_host() {
        // on the host the measurement is the face's, so a layout and its drawing cannot disagree
        let w = width("AAAA", 10.0, false);
        assert!((w - crate::font::text_width("AAAA", 10.0)).abs() < 1e-9);
        assert!(width("IIII", 10.0, false) < w, "the face is proportional");
    }
}
