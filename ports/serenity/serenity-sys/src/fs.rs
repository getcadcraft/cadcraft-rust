//! `sys/stat.h`, `dirent.h` and the filesystem half of `unistd.h`.
//!
//! `struct stat` here is transcribed field-for-field from
//! `Kernel/API/POSIX/sys/stat.h`: note that `st_size` comes after `st_rdev`, and that
//! `mode_t` is `u16`. The layout is asserted against a C compile in `ports/serenity/abi-check`.

use crate::types::{blkcnt_t, blksize_t, dev_t, gid_t, ino_t, mode_t, nlink_t, off_t, size_t, ssize_t, time_t, uid_t};
use core::ffi::{c_char, c_int, c_void};

pub const S_IFMT: mode_t = 0o170000;
pub const S_IFDIR: mode_t = 0o040000;
pub const S_IFCHR: mode_t = 0o020000;
pub const S_IFBLK: mode_t = 0o060000;
pub const S_IFREG: mode_t = 0o100000;
pub const S_IFIFO: mode_t = 0o010000;
pub const S_IFLNK: mode_t = 0o120000;
pub const S_IFSOCK: mode_t = 0o140000;

pub const S_ISUID: mode_t = 0o4000;
pub const S_ISGID: mode_t = 0o2000;
pub const S_ISVTX: mode_t = 0o1000;
pub const S_IRUSR: mode_t = 0o400;
pub const S_IWUSR: mode_t = 0o200;
pub const S_IXUSR: mode_t = 0o100;
pub const S_IRGRP: mode_t = 0o040;
pub const S_IWGRP: mode_t = 0o020;
pub const S_IXGRP: mode_t = 0o010;
pub const S_IROTH: mode_t = 0o004;
pub const S_IWOTH: mode_t = 0o002;
pub const S_IXOTH: mode_t = 0o001;
pub const S_IRWXU: mode_t = S_IRUSR | S_IWUSR | S_IXUSR;
pub const S_IRWXG: mode_t = S_IRGRP | S_IWGRP | S_IXGRP;
pub const S_IRWXO: mode_t = S_IROTH | S_IWOTH | S_IXOTH;

pub const UTIME_OMIT: i64 = -1;
pub const UTIME_NOW: i64 = -2;

/// `struct timespec` as SerenityOS defines it (`time_t tv_sec; long tv_nsec;`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct timespec {
    pub tv_sec: time_t,
    pub tv_nsec: i64,
}

/// `struct stat`.
///
/// Field order matters: `st_rdev` precedes `st_size`, unlike Linux. `size_of == 120`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct stat {
    pub st_dev: dev_t,
    pub st_ino: ino_t,
    pub st_mode: mode_t,
    pub st_nlink: nlink_t,
    pub st_uid: uid_t,
    pub st_gid: gid_t,
    pub st_rdev: dev_t,
    pub st_size: off_t,
    pub st_blksize: blksize_t,
    pub st_blocks: blkcnt_t,
    pub st_atim: timespec,
    pub st_mtim: timespec,
    pub st_ctim: timespec,
}

impl stat {
    #[must_use]
    pub const fn mode(&self) -> mode_t {
        self.st_mode
    }
    #[must_use]
    pub const fn size(&self) -> off_t {
        self.st_size
    }
    #[must_use]
    pub const fn is_dir(&self) -> bool {
        self.st_mode & S_IFMT == S_IFDIR
    }
    #[must_use]
    pub const fn is_file(&self) -> bool {
        self.st_mode & S_IFMT == S_IFREG
    }
    #[must_use]
    pub const fn is_symlink(&self) -> bool {
        self.st_mode & S_IFMT == S_IFLNK
    }
}

impl Default for stat {
    fn default() -> Self {
        // All-zero is a valid `struct stat` (a fresh fstat target).
        Self {
            st_dev: 0,
            st_ino: 0,
            st_mode: 0,
            st_nlink: 0,
            st_uid: 0,
            st_gid: 0,
            st_rdev: 0,
            st_size: 0,
            st_blksize: 0,
            st_blocks: 0,
            st_atim: timespec { tv_sec: 0, tv_nsec: 0 },
            st_mtim: timespec { tv_sec: 0, tv_nsec: 0 },
            st_ctim: timespec { tv_sec: 0, tv_nsec: 0 },
        }
    }
}

pub const DT_UNKNOWN: u8 = 0;
pub const DT_FIFO: u8 = 1;
pub const DT_CHR: u8 = 2;
pub const DT_DIR: u8 = 4;
pub const DT_BLK: u8 = 6;
pub const DT_REG: u8 = 8;
pub const DT_LNK: u8 = 10;
pub const DT_SOCK: u8 = 12;
pub const DT_WHT: u8 = 14;

/// `struct dirent`. `d_name` is a 256-byte inline array; `size_of == 280`.
#[repr(C)]
pub struct dirent {
    pub d_ino: ino_t,
    pub d_off: off_t,
    pub d_reclen: u16,
    pub d_type: u8,
    pub d_name: [c_char; 256],
}

impl dirent {
    /// The file name as bytes, up to the NUL.
    #[must_use]
    pub fn name_bytes(&self) -> &[u8] {
        let bytes = unsafe { core::slice::from_raw_parts(self.d_name.as_ptr().cast::<u8>(), self.d_name.len()) };
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        &bytes[..end]
    }
}

unsafe extern "C" {
    pub fn stat(path: *const c_char, buf: *mut stat) -> c_int;
    pub fn lstat(path: *const c_char, buf: *mut stat) -> c_int;
    pub fn fstat(fd: c_int, buf: *mut stat) -> c_int;
    pub fn fstatat(dirfd: c_int, path: *const c_char, buf: *mut stat, flags: c_int) -> c_int;
    pub fn chmod(path: *const c_char, mode: mode_t) -> c_int;
    pub fn fchmod(fd: c_int, mode: mode_t) -> c_int;
    pub fn mkdir(path: *const c_char, mode: mode_t) -> c_int;
    pub fn mkdirat(dirfd: c_int, path: *const c_char, mode: mode_t) -> c_int;
    pub fn umask(mask: mode_t) -> mode_t;
    pub fn futimens(fd: c_int, times: *const timespec) -> c_int;
    pub fn utimensat(dirfd: c_int, path: *const c_char, times: *const timespec, flag: c_int) -> c_int;

    pub fn opendir(name: *const c_char) -> *mut crate::DIR;
    pub fn fdopendir(fd: c_int) -> *mut crate::DIR;
    pub fn readdir(dir: *mut crate::DIR) -> *mut dirent;
    pub fn closedir(dir: *mut crate::DIR) -> c_int;
    pub fn rewinddir(dir: *mut crate::DIR);
    pub fn dirfd(dir: *mut crate::DIR) -> c_int;

    pub fn open(path: *const c_char, options: c_int, mode: mode_t) -> c_int;
    pub fn openat(dirfd: c_int, path: *const c_char, options: c_int, mode: mode_t) -> c_int;
    pub fn close(fd: c_int) -> c_int;
    pub fn read(fd: c_int, buf: *mut c_void, count: size_t) -> ssize_t;
    pub fn write(fd: c_int, buf: *const c_void, count: size_t) -> ssize_t;
    pub fn pread(fd: c_int, buf: *mut c_void, count: size_t, offset: off_t) -> ssize_t;
    pub fn pwrite(fd: c_int, buf: *const c_void, count: size_t, offset: off_t) -> ssize_t;
    pub fn lseek(fd: c_int, offset: off_t, whence: c_int) -> off_t;
    pub fn ftruncate(fd: c_int, length: off_t) -> c_int;
    pub fn truncate(path: *const c_char, length: off_t) -> c_int;
    pub fn fsync(fd: c_int) -> c_int;

    pub fn rename(old: *const c_char, new: *const c_char) -> c_int;
    pub fn renameat(olddirfd: c_int, old: *const c_char, newdirfd: c_int, new: *const c_char) -> c_int;
    pub fn remove(path: *const c_char) -> c_int;
    pub fn unlink(path: *const c_char) -> c_int;
    pub fn unlinkat(dirfd: c_int, path: *const c_char, flags: c_int) -> c_int;
    pub fn rmdir(path: *const c_char) -> c_int;
    pub fn link(old: *const c_char, new: *const c_char) -> c_int;
    pub fn symlink(target: *const c_char, linkpath: *const c_char) -> c_int;
    pub fn readlink(path: *const c_char, buf: *mut c_char, size: size_t) -> ssize_t;
    pub fn readlinkat(dirfd: c_int, path: *const c_char, buf: *mut c_char, size: size_t) -> ssize_t;
    pub fn access(path: *const c_char, mode: c_int) -> c_int;
    pub fn faccessat(dirfd: c_int, path: *const c_char, mode: c_int, flags: c_int) -> c_int;
    pub fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char;

    pub fn getcwd(buf: *mut c_char, size: size_t) -> *mut c_char;
    pub fn chdir(path: *const c_char) -> c_int;
    pub fn fchdir(fd: c_int) -> c_int;
    pub fn getdtablesize() -> c_int;
}

pub const SEEK_SET: c_int = 0;
pub const SEEK_CUR: c_int = 1;
pub const SEEK_END: c_int = 2;

pub const R_OK: c_int = 4;
pub const W_OK: c_int = 2;
pub const X_OK: c_int = 1;
pub const F_OK: c_int = 0;
