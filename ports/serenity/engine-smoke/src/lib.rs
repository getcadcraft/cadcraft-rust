//! The headless CadCraft engine as a **SerenityOS static library**.
//!
//! A C entry point over `cc-io-dwg`'s `read_dwg`, so a SerenityOS program (C++ with LibCore) can open a DWG with
//! the engine's crates. No UI.
//!
//! The ABI is deliberately plain C: byte pointer + length in, integers out. The point of this crate is to prove the
//! engine *links* for the target as a static library, not to expose a rich API.

#![allow(unsafe_code)] // this crate is an FFI boundary; the unsafe is two slice reconstructions

extern crate alloc;

// The host program owns memory and panics: this library is linked *into* a SerenityOS binary, so malloc/free and
// abort come from the libc that binary links. (Rust's allocator and panic handler are only its own for binaries.)
unsafe extern "C" {
    fn malloc(size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
    fn abort() -> !;
}

struct CAlloc;

unsafe impl core::alloc::GlobalAlloc for CAlloc {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        unsafe { malloc(layout.size()) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, _layout: core::alloc::Layout) {
        unsafe { free(ptr) }
    }
}

#[global_allocator]
static ALLOC: CAlloc = CAlloc;

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    unsafe { abort() }
}

use cc_io_dwg::read::{ReadOpts, read_dwg};
use cc_io_dwg::value::V;

/// Parse a DWG and return the number of objects the engine decoded, or a negative code:
/// -1 = null pointer, -2 = no report (not a DWG, or the file was refused).
///
/// # Safety
/// `bytes` must point to at least `len` readable bytes, or be null with `len == 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cadcraft_dwg_object_count(bytes: *const u8, len: usize) -> i64 {
    if bytes.is_null() {
        return -2;
    }
    let slice = unsafe { core::slice::from_raw_parts(bytes, len) };
    let model = read_dwg(slice, &ReadOpts { strict: false });
    match model.obj("report").and_then(|r| r.get("objects")) {
        Some(V::Num(n)) if n.is_finite() && *n >= 0.0 => *n as i64,
        _ => -2,
    }
}

/// The DWG version the file declares (`AC1015`, `AC1021`, …), copied into `out` as ASCII.
/// Returns the number of bytes written (0 when the version is unknown or there is no room).
///
/// # Safety
/// `out` must point to at least `cap` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cadcraft_dwg_version(bytes: *const u8, len: usize, out: *mut u8, cap: usize) -> usize {
    if bytes.is_null() || out.is_null() {
        return 0;
    }
    let slice = unsafe { core::slice::from_raw_parts(bytes, len) };
    let model = read_dwg(slice, &ReadOpts { strict: false });
    let Some(V::Str(v)) = model.get("version") else { return 0 };
    let src = v.as_bytes();
    let n = src.len().min(cap);
    unsafe { core::ptr::copy_nonoverlapping(src.as_ptr(), out, n) };
    n
}
