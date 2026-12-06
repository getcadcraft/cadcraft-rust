//! `sys/mman.h`: the constants here match SerenityOS's own values (`MAP_ANONYMOUS` is
//! 0x20, `MAP_STACK` 0x40, `MAP_FIXED_NOREPLACE` 0x400, plus Serenity-specific
//! `MAP_RANDOMIZED` and `MAP_PURGEABLE`).
#![allow(dead_code)]

use crate::types::{c_int, off_t, size_t};
use core::ffi::c_void;

pub const PROT_NONE: c_int = 0x0;
pub const PROT_READ: c_int = 0x1;
pub const PROT_WRITE: c_int = 0x2;
pub const PROT_EXEC: c_int = 0x4;

pub const MAP_FILE: c_int = 0x00;
pub const MAP_SHARED: c_int = 0x01;
pub const MAP_PRIVATE: c_int = 0x02;
pub const MAP_FIXED: c_int = 0x10;
pub const MAP_ANONYMOUS: c_int = 0x20;
pub const MAP_STACK: c_int = 0x40;
pub const MAP_NORESERVE: c_int = 0x80;
pub const MAP_RANDOMIZED: c_int = 0x100;
pub const MAP_PURGEABLE: c_int = 0x200;
pub const MAP_FIXED_NOREPLACE: c_int = 0x400;

pub const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

unsafe extern "C" {
    pub fn mmap(addr: *mut c_void, len: size_t, prot: c_int, flags: c_int, fd: c_int, offset: off_t) -> *mut c_void;
    pub fn munmap(addr: *mut c_void, len: size_t) -> c_int;
    pub fn mprotect(addr: *mut c_void, len: size_t, prot: c_int) -> c_int;
    pub fn mremap(old: *mut c_void, old_size: size_t, new_size: size_t, flags: c_int) -> *mut c_void;
    pub fn madvise(addr: *mut c_void, len: size_t, advice: c_int) -> c_int;
    pub fn mlock(addr: *const c_void, len: size_t) -> c_int;
    pub fn munlock(addr: *const c_void, len: size_t) -> c_int;
    pub fn msync(addr: *mut c_void, len: size_t, flags: c_int) -> c_int;
}
