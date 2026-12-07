//! The SerenityOS backend: SerenityOS libc through `serenity-sys`.
//!
//! This module is the only place in the workspace (outside `serenity-sys` itself) that contains
//! `unsafe`, and the crate sets `unsafe_code = "deny"` so it cannot spread: each `unsafe` block
//! below is a single libc call whose arguments were checked first (a NUL-terminated path buffer, a
//! live `DIR*`, a buffer whose length matches its pointer).

#![allow(unsafe_code)]

use super::{DirEntry, Error, Metadata, OpenOptions, Result, SeekFrom};
use serenity_sys::types::mode_t;
use serenity_sys::{DIR, errno as e, fcntl, fs, time, unistd};
use std::string::{String, ToString};
use std::vec::Vec;

pub fn errno_text(errno: i32) -> &'static str {
    let idx = usize::try_from(errno).unwrap_or(0);
    e::ERRNO_DESCRIPTIONS.get(idx).copied().unwrap_or("I/O error")
}

/// The `errno` value left by the last failing call.
fn last_errno() -> i32 {
    // `__errno_location` is ASM (`extern "C" { fn __errno_location() -> *mut c_int; }`).
    unsafe extern "C" {
        fn __errno_location() -> *mut core::ffi::c_int;
    }
    unsafe { *__errno_location() }
}

pub(crate) fn check(rc: i64) -> Result<i64> {
    if rc < 0 {
        let errno = last_errno();
        Err(Error::new(Some(errno), "I/O error"))
    } else {
        Ok(rc)
    }
}

/// A `&str` path as a NUL-terminated byte buffer (an interior NUL is rejected, not truncated).
fn cstring(path: &str) -> Result<Vec<u8>> {
    let bytes = path.as_bytes();
    if bytes.contains(&0) {
        return Err(Error::new(Some(e::EINVAL), "path contains a NUL byte"));
    }
    let mut v = Vec::with_capacity(bytes.len() + 1);
    v.extend_from_slice(bytes);
    v.push(0);
    Ok(v)
}

#[derive(Debug)]
pub struct File(i32);

impl File {
    pub fn open(path: &str, opts: OpenOptions) -> Result<Self> {
        let c = cstring(path)?;
        let mut flags = if opts.read && opts.write {
            fcntl::O_RDWR
        } else if opts.write {
            fcntl::O_WRONLY
        } else {
            fcntl::O_RDONLY
        };
        if opts.create {
            flags |= fcntl::O_CREAT;
        }
        if opts.truncate {
            flags |= fcntl::O_TRUNC;
        }
        if opts.append {
            flags |= fcntl::O_APPEND;
        }
        let mode: mode_t = 0o644;
        let fd = unsafe { fs::open(c.as_ptr().cast(), flags | fcntl::O_CLOEXEC, mode) };
        if fd < 0 {
            return Err(Error::new(Some(last_errno()), "I/O error"));
        }
        Ok(File(fd))
    }
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = unsafe { fs::read(self.0, buf.as_mut_ptr().cast(), buf.len()) };
        let n = check(n as i64)?;
        Ok(usize::try_from(n).unwrap_or(0))
    }
    pub fn write(&mut self, buf: &[u8]) -> Result<usize> {
        let n = unsafe { fs::write(self.0, buf.as_ptr().cast(), buf.len()) };
        let n = check(n as i64)?;
        Ok(usize::try_from(n).unwrap_or(0))
    }
    pub fn seek(&mut self, from: SeekFrom) -> Result<u64> {
        let (off, whence) = match from {
            SeekFrom::Start(n) => (i64::try_from(n).unwrap_or(i64::MAX), fs::SEEK_SET),
            SeekFrom::End(n) => (n, fs::SEEK_END),
            SeekFrom::Current(n) => (n, fs::SEEK_CUR),
        };
        let r = unsafe { fs::lseek(self.0, off, whence) };
        check(r).map(|v| u64::try_from(v).unwrap_or(0))
    }
    pub fn flush(&mut self) -> Result<()> {
        check(unsafe { fs::fsync(self.0) } as i64).map(|_| ())
    }
    pub fn metadata(&self) -> Result<Metadata> {
        let mut st = fs::stat::default();
        check(unsafe { fs::fstat(self.0, &mut st) } as i64)?;
        Ok(metadata_of(&st))
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            fs::close(self.0);
        }
    }
}

fn metadata_of(st: &fs::stat) -> Metadata {
    Metadata { is_file: st.is_file(), is_dir: st.is_dir(), is_symlink: st.is_symlink(), len: u64::try_from(st.st_size).unwrap_or(0) }
}

pub fn metadata(path: &str) -> Result<Metadata> {
    let c = cstring(path)?;
    let mut st = fs::stat::default();
    check(unsafe { fs::lstat(c.as_ptr().cast(), &mut st) } as i64)?;
    Ok(metadata_of(&st))
}

pub fn read_dir(path: &str) -> Result<Vec<DirEntry>> {
    let c = cstring(path)?;
    let dir: *mut DIR = unsafe { fs::opendir(c.as_ptr().cast()) };
    if dir.is_null() {
        return Err(Error::new(Some(last_errno()), "I/O error"));
    }
    let mut out = Vec::new();
    loop {
        let ent = unsafe { fs::readdir(dir) };
        if ent.is_null() {
            break;
        }
        let name = unsafe { (*ent).name_bytes() };
        if name == b"." || name == b".." || name.is_empty() {
            continue;
        }
        let is_dir = unsafe { (*ent).d_type } == fs::DT_DIR;
        out.push(DirEntry { name: String::from_utf8_lossy(name).to_string(), is_dir });
    }
    unsafe {
        fs::closedir(dir);
    }
    Ok(out)
}

pub fn create_dir(path: &str) -> Result<()> {
    let c = cstring(path)?;
    check(unsafe { fs::mkdir(c.as_ptr().cast(), 0o755) } as i64).map(|_| ())
}

pub fn remove_file(path: &str) -> Result<()> {
    let c = cstring(path)?;
    check(unsafe { fs::unlink(c.as_ptr().cast()) } as i64).map(|_| ())
}

pub fn rename(from: &str, to: &str) -> Result<()> {
    let a = cstring(from)?;
    let b = cstring(to)?;
    check(unsafe { fs::rename(a.as_ptr().cast(), b.as_ptr().cast()) } as i64).map(|_| ())
}

pub fn monotonic_ms() -> u64 {
    let mut ts = time::timespec { tv_sec: 0, tv_nsec: 0 };
    let rc = unsafe { time::clock_gettime(time::CLOCK_MONOTONIC, &mut ts) };
    if rc != 0 {
        return 0;
    }
    let secs = u64::try_from(ts.tv_sec).unwrap_or(0);
    let nanos = u64::try_from(ts.tv_nsec).unwrap_or(0);
    secs.saturating_mul(1000).saturating_add(nanos / 1_000_000)
}

pub fn unix_ms() -> u64 {
    let mut ts = time::timespec { tv_sec: 0, tv_nsec: 0 };
    let rc = unsafe { time::clock_gettime(time::CLOCK_REALTIME, &mut ts) };
    if rc != 0 {
        return 0;
    }
    let secs = u64::try_from(ts.tv_sec).unwrap_or(0);
    let nanos = u64::try_from(ts.tv_nsec).unwrap_or(0);
    secs.saturating_mul(1000).saturating_add(nanos / 1_000_000)
}

pub fn sleep_ms(ms: u64) {
    let req = time::timespec {
        tv_sec: i64::try_from(ms / 1000).unwrap_or(i64::MAX),
        tv_nsec: i64::try_from((ms % 1000) * 1_000_000).unwrap_or(0),
    };
    unsafe {
        time::nanosleep(&req, core::ptr::null_mut());
    }
}

/// SerenityOS keeps the command line in `/proc/self/cmdline`, NUL-separated; `std` would have given
/// it to us as `env::args`.
pub fn args() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(raw) = super::read("/proc/self/cmdline") else {
        return out;
    };
    for part in raw.split(|&b| b == 0) {
        if !part.is_empty() {
            out.push(String::from_utf8_lossy(part).to_string());
        }
    }
    if out.len() > 1 {
        out.remove(0); // the program name
    }
    out
}

pub fn var(name: &str) -> Option<String> {
    let key = std::format!("{name}=");
    let environ = unsafe { unistd::environ };
    if environ.is_null() {
        return None;
    }
    let mut i = 0usize;
    loop {
        let p = unsafe { *environ.add(i) };
        if p.is_null() {
            return None;
        }
        let bytes = unsafe { core::ffi::CStr::from_ptr(p) }.to_bytes();
        if let Some(rest) = bytes.strip_prefix(key.as_bytes()) {
            return Some(String::from_utf8_lossy(rest).to_string());
        }
        i += 1;
    }
}

pub fn write_fd(fd: i32, bytes: &[u8]) {
    let mut done = 0usize;
    while done < bytes.len() {
        let n = unsafe { fs::write(fd, bytes[done..].as_ptr().cast(), bytes.len() - done) };
        if n <= 0 {
            return;
        }
        done += usize::try_from(n).unwrap_or(0);
    }
}
