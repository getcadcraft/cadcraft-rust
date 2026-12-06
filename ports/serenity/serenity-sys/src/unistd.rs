//! `unistd.h`: process control, ids, standard descriptors, pipes.
#![allow(dead_code)]

use crate::types::{gid_t, pid_t, size_t, ssize_t, uid_t};
use core::ffi::{c_char, c_int};

pub const STDIN_FILENO: c_int = 0;
pub const STDOUT_FILENO: c_int = 1;
pub const STDERR_FILENO: c_int = 2;

pub const _SC_MONOTONIC_CLOCK: c_int = 0;
pub const _SC_NPROCESSORS_CONF: c_int = 1;
pub const _SC_NPROCESSORS_ONLN: c_int = 2;
pub const _SC_OPEN_MAX: c_int = 3;
pub const _SC_HOST_NAME_MAX: c_int = 4;
pub const _SC_TTY_NAME_MAX: c_int = 5;
pub const _SC_PAGESIZE: c_int = 6;
pub const _SC_CLK_TCK: c_int = 9;

unsafe extern "C" {
    /// The process environment, `char**` NUL-terminated.
    pub static mut environ: *mut *mut c_char;

    pub fn fork() -> pid_t;
    pub fn execve(path: *const c_char, argv: *const *const c_char, envp: *const *const c_char) -> c_int;
    pub fn execv(path: *const c_char, argv: *const *const c_char) -> c_int;
    pub fn execvp(file: *const c_char, argv: *const *const c_char) -> c_int;
    pub fn _exit(status: c_int) -> !;

    pub fn getpid() -> pid_t;
    pub fn getppid() -> pid_t;
    pub fn gettid() -> c_int;
    pub fn getuid() -> uid_t;
    pub fn geteuid() -> uid_t;
    pub fn getgid() -> gid_t;
    pub fn getegid() -> gid_t;
    pub fn getpgid(pid: pid_t) -> pid_t;
    pub fn setpgid(pid: pid_t, pgid: pid_t) -> c_int;
    pub fn getsid(pid: pid_t) -> pid_t;
    pub fn setsid() -> pid_t;

    pub fn dup(fd: c_int) -> c_int;
    pub fn dup2(old: c_int, new: c_int) -> c_int;
    pub fn pipe(fds: *mut c_int) -> c_int;
    pub fn pipe2(fds: *mut c_int, flags: c_int) -> c_int;

    pub fn isatty(fd: c_int) -> c_int;
    pub fn ttyname(fd: c_int) -> *mut c_char;
    pub fn ttyname_r(fd: c_int, buf: *mut c_char, len: size_t) -> c_int;

    pub fn sleep(seconds: core::ffi::c_uint) -> core::ffi::c_uint;
    pub fn usleep(usec: crate::types::useconds_t) -> c_int;
    pub fn pause() -> c_int;
    pub fn alarm(seconds: core::ffi::c_uint) -> core::ffi::c_uint;

    pub fn gethostname(buf: *mut c_char, len: size_t) -> c_int;
    pub fn sethostname(name: *const c_char, len: ssize_t) -> c_int;
    pub fn getpagesize() -> c_int;
    pub fn sysconf(name: c_int) -> core::ffi::c_long;
    pub fn getdtablesize() -> c_int;
    pub fn get_process_name(buf: *mut c_char, len: c_int) -> c_int;
    pub fn set_process_name(name: *const c_char, len: size_t) -> c_int;

    pub fn read(fd: c_int, buf: *mut core::ffi::c_void, count: size_t) -> ssize_t;
    pub fn write(fd: c_int, buf: *const core::ffi::c_void, count: size_t) -> ssize_t;
    pub fn close(fd: c_int) -> c_int;
    pub fn lseek(fd: c_int, offset: crate::types::off_t, whence: c_int) -> crate::types::off_t;
    pub fn fsync(fd: c_int) -> c_int;
}
