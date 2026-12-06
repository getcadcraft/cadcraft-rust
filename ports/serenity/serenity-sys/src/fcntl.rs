//! `fcntl.h`: open flags and `fcntl` commands.
//!
//! **SerenityOS's `O_RDONLY` is 1, not 0.** `O_ACCMODE` is `O_RDONLY | O_WRONLY`, so an access
//! mode is a bitmask with one of the two low bits set. Code that tests `flags & O_ACCMODE == 0`
//! (a Linux habit) never matches here.
#![allow(dead_code)]

use crate::types::off_t;

pub const F_DUPFD: i32 = 0;
pub const F_GETFD: i32 = 1;
pub const F_SETFD: i32 = 2;
pub const F_GETFL: i32 = 3;
pub const F_SETFL: i32 = 4;
pub const F_ISTTY: i32 = 5;
pub const F_GETLK: i32 = 6;
pub const F_SETLK: i32 = 7;
pub const F_SETLKW: i32 = 8;
pub const F_DUPFD_CLOEXEC: i32 = 9;

pub const FD_CLOEXEC: i32 = 1;

pub const O_RDONLY: i32 = 1 << 0;
pub const O_WRONLY: i32 = 1 << 1;
pub const O_RDWR: i32 = O_RDONLY | O_WRONLY;
pub const O_ACCMODE: i32 = O_RDONLY | O_WRONLY;
pub const O_EXEC: i32 = 1 << 2;
pub const O_CREAT: i32 = 1 << 3;
pub const O_EXCL: i32 = 1 << 4;
pub const O_NOCTTY: i32 = 1 << 5;
pub const O_TRUNC: i32 = 1 << 6;
pub const O_APPEND: i32 = 1 << 7;
pub const O_NONBLOCK: i32 = 1 << 8;
pub const O_DIRECTORY: i32 = 1 << 9;
pub const O_NOFOLLOW: i32 = 1 << 10;
pub const O_CLOEXEC: i32 = 1 << 11;
pub const O_DIRECT: i32 = 1 << 12;
pub const O_SYNC: i32 = 1 << 13;

pub const AT_FDCWD: i32 = -100;
pub const AT_SYMLINK_NOFOLLOW: i32 = 0x100;
pub const AT_REMOVEDIR: i32 = 0x200;
pub const AT_EACCESS: i32 = 0x400;

pub const F_RDLCK: i16 = 0;
pub const F_WRLCK: i16 = 1;
pub const F_UNLCK: i16 = 2;

/// `struct flock`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct flock {
    pub l_type: i16,
    pub l_whence: i16,
    pub l_start: off_t,
    pub l_len: off_t,
    pub l_pid: crate::types::pid_t,
}
