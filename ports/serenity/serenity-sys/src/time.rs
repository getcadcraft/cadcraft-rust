//! `time.h` and `sys/time.h`.
//!
//! `struct timespec` is 16 bytes (`time_t tv_sec; long tv_nsec;`); `struct tm` has the
//! POSIX nine `int` fields and **no** `tm_gmtoff`/`tm_zone` (SerenityOS's `tm` stops at
//! `tm_isdst`), which matters if code copies a glibc-shaped `tm`.

pub use crate::fs::timespec;
use crate::types::{clock_t, clockid_t, size_t, time_t};
use core::ffi::{c_char, c_int};

pub const CLOCK_REALTIME: clockid_t = 0;
pub const CLOCK_MONOTONIC: clockid_t = 1;
pub const CLOCK_MONOTONIC_RAW: clockid_t = 2;
pub const CLOCK_REALTIME_COARSE: clockid_t = 3;
pub const CLOCK_MONOTONIC_COARSE: clockid_t = 4;
pub const CLOCK_ID_COUNT: clockid_t = 5;

pub const TIMER_ABSTIME: c_int = 1;
pub const CLOCKS_PER_SEC: clock_t = 1000;
pub const TIME_UTC: c_int = 0;

/// `struct timeval` (`tv_sec: i64`, `tv_usec: i64`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct timeval {
    pub tv_sec: time_t,
    pub tv_usec: i64,
}

/// `struct tm`. Nine `int`s; no `tm_gmtoff`, no `tm_zone`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct tm {
    pub tm_sec: c_int,
    pub tm_min: c_int,
    pub tm_hour: c_int,
    pub tm_mday: c_int,
    pub tm_mon: c_int,
    pub tm_year: c_int,
    pub tm_wday: c_int,
    pub tm_yday: c_int,
    pub tm_isdst: c_int,
}

/// `struct timezone` (deprecated POSIX, present here).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct timezone {
    pub tz_minuteswest: c_int,
    pub tz_dsttime: c_int,
}

unsafe extern "C" {
    pub fn clock_gettime(clock: clockid_t, tp: *mut timespec) -> c_int;
    pub fn clock_settime(clock: clockid_t, tp: *const timespec) -> c_int;
    pub fn clock_getres(clock: clockid_t, res: *mut timespec) -> c_int;
    pub fn clock_nanosleep(clock: clockid_t, flags: c_int, request: *const timespec, remain: *mut timespec) -> c_int;
    pub fn nanosleep(request: *const timespec, remain: *mut timespec) -> c_int;
    pub fn time(t: *mut time_t) -> time_t;
    pub fn clock() -> clock_t;
    pub fn gettimeofday(tv: *mut timeval, tz: *mut core::ffi::c_void) -> c_int;
    pub fn settimeofday(tv: *const timeval, tz: *const core::ffi::c_void) -> c_int;
    pub fn timespec_get(ts: *mut timespec, base: c_int) -> c_int;

    pub fn localtime(t: *const time_t) -> *mut tm;
    pub fn localtime_r(t: *const time_t, out: *mut tm) -> *mut tm;
    pub fn gmtime(t: *const time_t) -> *mut tm;
    pub fn gmtime_r(t: *const time_t, out: *mut tm) -> *mut tm;
    pub fn mktime(tm: *mut tm) -> time_t;
    pub fn timegm(tm: *mut tm) -> time_t;
    pub fn tzset();
    pub fn strftime(s: *mut c_char, maxsize: size_t, format: *const c_char, tm: *const tm) -> size_t;
}
