//! `poll.h`.
#![allow(dead_code)]

use crate::fs::timespec;
use crate::signal::sigset_t;
use core::ffi::c_int;

pub const POLLIN: i16 = 1 << 0;
pub const POLLPRI: i16 = 1 << 1;
pub const POLLOUT: i16 = 1 << 2;
pub const POLLERR: i16 = 1 << 3;
pub const POLLHUP: i16 = 1 << 4;
pub const POLLNVAL: i16 = 1 << 5;
pub const POLLWRBAND: i16 = 1 << 12;
pub const POLLRDHUP: i16 = 1 << 13;

pub type nfds_t = u32;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct pollfd {
    pub fd: c_int,
    pub events: i16,
    pub revents: i16,
}

unsafe extern "C" {
    pub fn poll(fds: *mut pollfd, nfds: nfds_t, timeout: c_int) -> c_int;
    pub fn ppoll(fds: *mut pollfd, nfds: nfds_t, timeout: *const timespec, sigmask: *const sigset_t) -> c_int;
}
