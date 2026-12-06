//! Raw FFI bindings for the SerenityOS libc, x86_64.
//!
//! The `libc` crate has no SerenityOS support upstream (<https://github.com/rust-lang/libc/issues/5681>; the
//! port patches in a fork so `std` can use it), and `rustc` no longer ships a SerenityOS target
//! (<https://github.com/rust-lang/rust/pull/164483> re-adds `x86_64-unknown-serenity` as tier 3, and this tree
//! builds `std` for it with `-Zbuild-std`). This crate is the port's own half:
//! the C ABI of SerenityOS's libc, transcribed from the headers in
//! `SerenityOS/serenity` (`Userland/Libraries/LibC`, `Kernel/API/POSIX`).
//!
//! Everything here is `unsafe` by nature and is confined to this crate, the single audited
//! boundary of the port. Higher layers use `cc-platform` over it and stay `#![forbid(unsafe_code)]`.
//!
//! ABI notes that differ from Linux and bite if copied from `libc`:
//! - `mode_t` is **u16**, not u32.
//! - `O_RDONLY` is **1**, not 0 (`O_ACCMODE` is `O_RDONLY | O_WRONLY`, i.e. both low bits).
//! - errno numbers are a dense 1..=82 sequence defined by `ENUMERATE_ERRNO_CODES`, not Linux's values.
//! - `struct stat` field order puts `st_size` after `st_rdev`.
//! - `pthread_mutex_t` is a 16-byte Linux-`Mutex`-like struct (lock/owner/level/type).

#![no_std]
// This crate declares SerenityOS's libc, whose `open` is not the host's runtime `open`. rustc's
// `invalid_runtime_symbol_definitions` check only fires when the crate is built as a host test harness (the library
// itself is `no_std` and never links the host std), and there is nothing in a file of declarations to test.
#![allow(non_camel_case_types, clippy::missing_safety_doc, invalid_runtime_symbol_definitions)]

pub mod errno;
pub mod fcntl;
pub mod fs;
pub mod mman;
pub mod poll;
pub mod pthread;
pub mod signal;
pub mod time;
pub mod unistd;

/// SerenityOS C types, `x86_64` (LP64 widths, but SerenityOS's own — see the crate docs).
pub mod types {
    pub use core::ffi::{c_char, c_double, c_float, c_int, c_long, c_longlong, c_short, c_uint, c_ulong, c_ulonglong, c_void};

    pub type size_t = usize;
    pub type ssize_t = isize;
    pub type off_t = i64;
    pub type ino_t = u64;
    pub type dev_t = u64;
    pub type mode_t = u16;
    pub type nlink_t = u64;
    pub type uid_t = u32;
    pub type gid_t = u32;
    pub type blkcnt_t = u64;
    pub type blksize_t = u64;
    pub type time_t = i64;
    pub type suseconds_t = i64;
    pub type useconds_t = u32;
    pub type clock_t = u64;
    pub type pid_t = i32;
    pub type id_t = i32;
    pub type socklen_t = u32;
    /// `typedef int pthread_t` — a Tid, not a pointer.
    pub type pthread_t = i32;
    pub type pthread_key_t = i32;
    pub type pthread_once_t = u32;
    pub type clockid_t = i32;
    pub type sighandler_t = Option<unsafe extern "C" fn(c_int)>;
}

/// An opaque C `struct DIR`, only ever handled behind a pointer.
#[repr(C)]
pub struct DIR {
    _private: [u8; 0],
}
