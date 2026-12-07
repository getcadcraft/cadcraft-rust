//! SerenityOS. The declarations come from the SerenityOS authors' libc work of 2022 (Kling, Bertalan, Kaster), as
//! carried by the port; adapted here to this libc version (crate-relative paths, the shared prelude).

use crate::prelude::*;

pub type wchar_t = i32;

pub type blkcnt_t = u32;
pub type blksize_t = u32;
pub type clock_t = u32;
pub type clockid_t = crate::c_int;
pub type dev_t = u32;
pub type fsblkcnt_t = u64;
pub type fsfilcnt_t = u64;
pub type ino_t = u64;
pub type mode_t = u16;
pub type nfds_t = u32;
pub type nlink_t = u32;
pub type off_t = i64;
pub type pthread_t = crate::c_int;
pub type pthread_attr_t = *mut crate::c_void;

pub type Elf32_Addr = u32;
pub type Elf32_Half = u16;
pub type Elf32_Off = u32;
pub type Elf32_Sword = i32;
pub type Elf32_Word = u32;

pub type Elf64_Addr = u64;
pub type Elf64_Half = u16;
pub type Elf64_Off = u64;
pub type Elf64_Sword = i32;
pub type Elf64_Sxword = i64;
pub type Elf64_Word = u32;
pub type Elf64_Xword = u64;

cfg_if! {
    if #[cfg(target_pointer_width = "64")] {
        type Elf_Addr = Elf64_Addr;
        type Elf_Half = Elf64_Half;
        type Elf_Phdr = Elf64_Phdr;
    } else if #[cfg(target_pointer_width = "32")] {
        type Elf_Addr = Elf32_Addr;
        type Elf_Half = Elf32_Half;
        type Elf_Phdr = Elf32_Phdr;
    }
}

#[derive(Debug)]
pub struct pthread_cond_t {
    __mutex: *mut crate::c_void,
    __value: u32,
    __clockid: crate::c_int,
}

#[derive(Debug, Copy, Clone)]
pub struct pthread_condattr_t {
    __clockid: crate::c_int,
}

// Must be usize due to libstd/sys_common/thread_local.rs,
// should technically be *mut crate::c_void
pub type pthread_key_t = usize;

#[derive(Debug, Copy, Clone)]
pub struct pthread_mutex_t {
    __lock: u32,
    __owner: pthread_t,
    __level: i32,
    __type: i32,
}

#[derive(Debug, Copy, Clone)]
pub struct pthread_mutexattr_t {
    __type: i32,
}

pub type pthread_rwlock_t = u64;
pub type pthread_rwlockattr_t = *mut crate::c_void;
pub type rlim_t = crate::size_t;
pub type sa_family_t = u16;
pub type sem_t = *mut crate::c_void;
pub type sigset_t = u32;
pub type socklen_t = u32;
pub type speed_t = u32;
pub type suseconds_t = i32;
pub type tcflag_t = u32;
pub type time_t = i64;

#[cfg_attr(feature = "extra_traits", derive(Debug))]
pub enum timezone {}

impl Copy for timezone {}

impl Clone for timezone {
    fn clone(&self) -> timezone {
        *self
    }
}

s_no_extra_traits! {
    #[repr(C)]
    pub struct utsname {
        pub sysname: [crate::c_char; UTSLENGTH],
        pub nodename: [crate::c_char; UTSLENGTH],
        pub release: [crate::c_char; UTSLENGTH],
        pub version: [crate::c_char; UTSLENGTH],
        pub machine: [crate::c_char; UTSLENGTH],
        pub domainname: [crate::c_char; UTSLENGTH],
    }

    pub struct dirent {
        pub d_ino: crate::ino_t,
        pub d_off: crate::off_t,
        pub d_reclen: crate::c_ushort,
        pub d_type: crate::c_uchar,
        pub d_name: [crate::c_char; 256],
    }

    pub struct sockaddr_un {
        pub sun_family: crate::sa_family_t,
        pub sun_path: [crate::c_char; 108]
    }

    pub struct sockaddr_storage {
        pub ss_family: crate::sa_family_t,
        __ss_padding: [
            u8;
            128 -
            core::mem::size_of::<sa_family_t>() -
            core::mem::size_of::<c_ulong>()
        ],
        __ss_align: crate::c_ulong,
    }
}

s! {
    pub struct addrinfo {
        pub ai_flags: crate::c_int,
        pub ai_family: crate::c_int,
        pub ai_socktype: crate::c_int,
        pub ai_protocol: crate::c_int,
        pub ai_addrlen: crate::size_t,
        pub ai_canonname: *mut crate::c_char,
        pub ai_addr: *mut crate::sockaddr,
        pub ai_next: *mut crate::addrinfo,
    }

    pub struct Dl_info {
        pub dli_fname: *const crate::c_char,
        pub dli_fbase: *mut crate::c_void,
        pub dli_sname: *const crate::c_char,
        pub dli_saddr: *mut crate::c_void,
    }

    pub struct epoll_event {
        pub events: u32,
        pub u64: u64,
        pub _pad: u64,
    }

    pub struct fd_set {
        fds_bits: [crate::c_ulong; crate::FD_SETSIZE / ULONG_SIZE],
    }

    pub struct in_addr {
        pub s_addr: crate::in_addr_t,
    }

    pub struct ip_mreq {
        pub imr_multiaddr: crate::in_addr,
        pub imr_interface: crate::in_addr,
    }

    pub struct lconv {
        pub decimal_point: *const crate::c_char,
        pub thousands_sep: *const crate::c_char,
        pub grouping: *const crate::c_char,
        pub int_curr_symbol: *const crate::c_char,
        pub currency_symbol: *const crate::c_char,
        pub mon_decimal_point: *const crate::c_char,
        pub mon_thousands_sep: *const crate::c_char,
        pub mon_grouping: *const crate::c_char,
        pub negative_sign: *const crate::c_char,
        pub positive_sign: *const crate::c_char,
        pub int_frac_digits: crate::c_char,
        pub frac_digits: crate::c_char,
        pub p_cs_precedes: crate::c_char,
        pub p_sep_by_space: crate::c_char,
        pub n_cs_precedes: crate::c_char,
        pub n_sep_by_space: crate::c_char,
        pub p_sign_posn: crate::c_char,
        pub n_sign_posn: crate::c_char,
    }

    pub struct passwd {
        pub pw_name: *mut crate::c_char,
        pub pw_passwd: *mut crate::c_char,
        pub pw_uid: crate::uid_t,
        pub pw_gid: crate::gid_t,
        pub pw_gecos: *mut crate::c_char,
        pub pw_dir: *mut crate::c_char,
        pub pw_shell: *mut crate::c_char,
    }

    pub struct sigaction {
        pub sa_sigaction: crate::sighandler_t,
        pub sa_mask: crate::sigset_t,
        pub sa_flags: crate::c_int,
    }

    pub struct siginfo_t {
        pub si_signo: crate::c_int,
        pub si_code: crate::c_int,
        pub si_errno: crate::c_int,
        pub si_pid: crate::c_int,
        pub si_uid: crate::uid_t,
        pub si_addr: *mut crate::c_void,
        pub si_status: crate::c_int,
        pub si_band: crate::c_int,
        pub si_value: *mut crate::c_void,
    }

    pub struct sockaddr {
        pub sa_family: crate::sa_family_t,
        pub sa_data: [crate::c_char; 14],
    }

    pub struct sockaddr_in {
        pub sin_family: crate::sa_family_t,
        pub sin_port: crate::in_port_t,
        pub sin_addr: crate::in_addr,
        pub sin_zero: [crate::c_char; 8],
    }

    pub struct sockaddr_in6 {
        pub sin6_family: crate::sa_family_t,
        pub sin6_port: crate::in_port_t,
        pub sin6_flowinfo: u32,
        pub sin6_addr: crate::in6_addr,
        pub sin6_scope_id: u32,
    }

    pub struct stat {
        pub st_dev: crate::dev_t,
        pub st_ino: crate::ino_t,
        pub st_mode: crate::mode_t,
        pub st_nlink: crate::nlink_t,
        pub st_uid: crate::uid_t,
        pub st_gid: crate::gid_t,
        pub st_rdev: crate::dev_t,
        pub st_size: crate::off_t,
        pub st_blksize: crate::blksize_t,
        pub st_blocks: crate::blkcnt_t,
        pub st_atime: crate::time_t,
        pub st_atime_nsec: crate::c_long,
        pub st_mtime: crate::time_t,
        pub st_mtime_nsec: crate::c_long,
        pub st_ctime: crate::time_t,
        pub st_ctime_nsec: crate::c_long,
    }

    pub struct statvfs {
        pub f_bsize: crate::c_ulong,
        pub f_frsize: crate::c_ulong,
        pub f_blocks: crate::fsblkcnt_t,
        pub f_bfree: crate::fsblkcnt_t,
        pub f_bavail: crate::fsblkcnt_t,
        pub f_files: crate::fsfilcnt_t,
        pub f_ffree: crate::fsfilcnt_t,
        pub f_favail: crate::fsfilcnt_t,
        pub f_fsid: crate::c_ulong,
        pub f_flag: crate::c_ulong,
        pub f_namemax: crate::c_ulong,
    }

    pub struct termios {
        pub c_iflag: crate::tcflag_t,
        pub c_oflag: crate::tcflag_t,
        pub c_cflag: crate::tcflag_t,
        pub c_lflag: crate::tcflag_t,
        pub c_line: crate::cc_t,
        pub c_cc: [crate::cc_t; crate::NCCS],
        pub c_ispeed: crate::speed_t,
        pub c_ospeed: crate::speed_t,
    }

    pub struct tm {
        pub tm_sec: crate::c_int,
        pub tm_min: crate::c_int,
        pub tm_hour: crate::c_int,
        pub tm_mday: crate::c_int,
        pub tm_mon: crate::c_int,
        pub tm_year: crate::c_int,
        pub tm_wday: crate::c_int,
        pub tm_yday: crate::c_int,
        pub tm_isdst: crate::c_int,
        pub tm_gmtoff: crate::c_long,
        pub tm_zone: *const crate::c_char,
    }

    pub struct Elf32_Phdr {
        pub p_type: Elf32_Word,
        pub p_offset: Elf32_Off,
        pub p_vaddr: Elf32_Addr,
        pub p_paddr: Elf32_Addr,
        pub p_filesz: Elf32_Word,
        pub p_memsz: Elf32_Word,
        pub p_flags: Elf32_Word,
        pub p_align: Elf32_Word,
    }

    pub struct Elf64_Phdr {
        pub p_type: Elf64_Word,
        pub p_flags: Elf64_Word,
        pub p_offset: Elf64_Off,
        pub p_vaddr: Elf64_Addr,
        pub p_paddr: Elf64_Addr,
        pub p_filesz: Elf64_Xword,
        pub p_memsz: Elf64_Xword,
        pub p_align: Elf64_Xword,
    }

    pub struct dl_phdr_info {
        pub dlpi_addr: Elf_Addr,
        pub dlpi_name: *const crate::c_char,
        pub dlpi_phdr: *const Elf_Phdr,
        pub dlpi_phnum: Elf_Half,
    }
}

pub const UTSLENGTH: usize = 65;

// intentionally not public, only used for fd_set
cfg_if! {
    if #[cfg(target_pointer_width = "32")] {
        const ULONG_SIZE: usize = 32;
    } else if #[cfg(target_pointer_width = "64")] {
        const ULONG_SIZE: usize = 64;
    } else {
        // Unknown target_pointer_width
    }
}

// limits.h
pub const PATH_MAX: crate::c_int = 4096;

// fcntl.h
pub const F_GETLK: crate::c_int = 5;
pub const F_SETLK: crate::c_int = 6;
pub const F_SETLKW: crate::c_int = 7;

pub const AT_FDCWD: crate::c_int = -100;
pub const AT_SYMLINK_NOFOLLOW: crate::c_int = 0x100;
pub const AT_REMOVEDIR: crate::c_int = 0x200;

pub const RTLD_DEFAULT: *mut crate::c_void = 0i64 as *mut crate::c_void;

// dlfcn.h
pub const RTLD_LAZY: crate::c_int = 0x0001;
pub const RTLD_NOW: crate::c_int = 0x0002;
pub const RTLD_GLOBAL: crate::c_int = 0x0100;
pub const RTLD_LOCAL: crate::c_int = 0x0000;

// errno.h
pub const EPERM: crate::c_int = 1; /* Operation not permitted */
pub const ENOENT: crate::c_int = 2; /* No such file or directory */
pub const ESRCH: crate::c_int = 3; /* No such process */
pub const EINTR: crate::c_int = 4; /* Interrupted syscall */
pub const EIO: crate::c_int = 5; /* I/O error */
pub const ENXIO: crate::c_int = 6; /* No such device or address */
pub const E2BIG: crate::c_int = 7; /* Argument list too long */
pub const ENOEXEC: crate::c_int = 8; /* Exec format error */
pub const EBADF: crate::c_int = 9; /* Bad fd number */
pub const ECHILD: crate::c_int = 10; /* No child processes */
pub const EAGAIN: crate::c_int = 11; /* Try again */
pub const EWOULDBLOCK: crate::c_int = 11; /* Try again */
pub const ENOMEM: crate::c_int = 12; /* Out of memory */
pub const EACCES: crate::c_int = 13; /* Permission denied */
pub const EFAULT: crate::c_int = 14; /* Bad address */
pub const ENOTBLK: crate::c_int = 15; /* Block device required */
pub const EBUSY: crate::c_int = 16; /* Device or resource busy */
pub const EEXIST: crate::c_int = 17; /* File already exists */
pub const EXDEV: crate::c_int = 18; /* Cross-device link */
pub const ENODEV: crate::c_int = 19; /* No such device */
pub const ENOTDIR: crate::c_int = 20; /* Not a directory */
pub const EISDIR: crate::c_int = 21; /* Is a directory */
pub const EINVAL: crate::c_int = 22; /* Invalid argument */
pub const ENFILE: crate::c_int = 23; /* File table overflow */
pub const EMFILE: crate::c_int = 24; /* Too many open files */
pub const ENOTTY: crate::c_int = 25; /* Not a TTY */
pub const ETXTBSY: crate::c_int = 26; /* Text file busy */
pub const EFBIG: crate::c_int = 27; /* File too large */
pub const ENOSPC: crate::c_int = 28; /* No space left on device */
pub const ESPIPE: crate::c_int = 29; /* Illegal seek */
pub const EROFS: crate::c_int = 30; /* Read-only filesystem */
pub const EMLINK: crate::c_int = 31; /* Too many links */
pub const EPIPE: crate::c_int = 32; /* Broken pipe */
pub const ERANGE: crate::c_int = 33; /* Range error */
pub const ENAMETOOLONG: crate::c_int = 34; /* Name too long */
pub const ELOOP: crate::c_int = 35; /* Too many symlinks */
pub const EOVERFLOW: crate::c_int = 36; /* Overflow */
pub const EOPNOTSUPP: crate::c_int = 37; /* Operation not supported */
pub const ENOSYS: crate::c_int = 38; /* No such syscall */
pub const ENOTIMPL: crate::c_int = 39; /* Not implemented */
pub const EAFNOSUPPORT: crate::c_int = 40; /* Address family not supported */
pub const ENOTSOCK: crate::c_int = 41; /* Not a socket */
pub const EADDRINUSE: crate::c_int = 42; /* Address in use */
pub const ENOTEMPTY: crate::c_int = 43; /* Directory not empty */
pub const EDOM: crate::c_int = 44; /* Math argument out of domain */
pub const ECONNREFUSED: crate::c_int = 45; /* Connection refused */
pub const EHOSTDOWN: crate::c_int = 46; /* Host is down */
pub const EADDRNOTAVAIL: crate::c_int = 47; /* Address not available */
pub const EISCONN: crate::c_int = 48; /* Already connected */
pub const ECONNABORTED: crate::c_int = 49; /* Connection aborted */
pub const EALREADY: crate::c_int = 50; /* Connection already in progress */
pub const ECONNRESET: crate::c_int = 51; /* Connection reset */
pub const EDESTADDRREQ: crate::c_int = 52; /* Destination address required */
pub const EHOSTUNREACH: crate::c_int = 53; /* Host unreachable */
pub const EILSEQ: crate::c_int = 54; /* Illegal byte sequence */
pub const EMSGSIZE: crate::c_int = 55; /* Message size */
pub const ENETDOWN: crate::c_int = 56; /* Network down */
pub const ENETUNREACH: crate::c_int = 57; /* Network unreachable */
pub const ENETRESET: crate::c_int = 58; /* Network reset */
pub const ENOBUFS: crate::c_int = 59; /* No buffer space */
pub const ENOLCK: crate::c_int = 60; /* No lock available */
pub const ENOMSG: crate::c_int = 61; /* No message */
pub const ENOPROTOOPT: crate::c_int = 62; /* No protocol option */
pub const ENOTCONN: crate::c_int = 63; /* Not connected */
pub const ESHUTDOWN: crate::c_int = 64; /* Transport endpoint has shutdown */
pub const ETOOMANYREFS: crate::c_int = 65; /* Too many references */
pub const ESOCKTNOSUPPORT: crate::c_int = 66; /* Socket type not supported */
pub const EPROTONOSUPPORT: crate::c_int = 67; /* Protocol not supported */
pub const EDEADLK: crate::c_int = 68; /* Resource deadlock would occur */
pub const ETIMEDOUT: crate::c_int = 69; /* Timed out */
pub const EPROTOTYPE: crate::c_int = 70; /* Wrong protocol type */
pub const EINPROGRESS: crate::c_int = 71; /* Operation in progress */
pub const ENOTHREAD: crate::c_int = 72; /* No such thread */
pub const EPROTO: crate::c_int = 73; /* Protocol error */
pub const ENOTSUP: crate::c_int = 74; /* Not supported */
pub const EPFNOSUPPORT: crate::c_int = 75; /* Protocol family not supported */
pub const EDIRINTOSELF: crate::c_int = 76; /* Cannot make directory a subdirectory of itself */
pub const EDQUOT: crate::c_int = 77; /* Quota exceeded */
pub const ENOTRECOVERABLE: crate::c_int = 78; /* State not recoverable */
pub const ECANCELED: crate::c_int = 79; /* Operation cancelled */
pub const EPROMISEVIOLATION: crate::c_int = 80; /* The process has a promise violation */
pub const ESTALE: crate::c_int = 81; /* Stale network file handle */

// fcntl.h
pub const F_DUPFD: crate::c_int = 0;
pub const F_GETFD: crate::c_int = 1;
pub const F_SETFD: crate::c_int = 2;
pub const F_GETFL: crate::c_int = 3;
pub const F_SETFL: crate::c_int = 4;
pub const F_DUPFD_CLOEXEC: crate::c_int = crate::F_DUPFD;

pub const FD_CLOEXEC: crate::c_int = 1;
pub const O_RDONLY: crate::c_int = (1 << 0);
pub const O_WRONLY: crate::c_int = (1 << 2);
pub const O_RDWR: crate::c_int = (O_RDONLY | O_WRONLY);
pub const O_CREAT: crate::c_int = (1 << 3);
pub const O_EXCL: crate::c_int = (1 << 4);
pub const O_TRUNC: crate::c_int = (1 << 6);
pub const O_APPEND: crate::c_int = (1 << 7);
pub const O_NONBLOCK: crate::c_int = (1 << 8);
pub const O_DIRECTORY: crate::c_int = (1 << 9);
pub const O_NOFOLLOW: crate::c_int = (1 << 10);
pub const O_CLOEXEC: crate::c_int = (1 << 11);

// FIXME: These don't exist in SerenityOS at the moment:
pub const O_ACCMODE: crate::c_int = 0x0003_0000;
pub const O_SHLOCK: crate::c_int = 0x0010_0000;
pub const O_EXLOCK: crate::c_int = 0x0020_0000;
pub const O_ASYNC: crate::c_int = 0x0040_0000;
pub const O_FSYNC: crate::c_int = 0x0080_0000;
pub const O_PATH: crate::c_int = 0x2000_0000;
pub const O_SYMLINK: crate::c_int = 0x4000_0000;

// netdb.h
pub const AI_PASSIVE: crate::c_int = 0x0001;
pub const AI_CANONNAME: crate::c_int = 0x0002;
pub const AI_NUMERICHOST: crate::c_int = 0x0004;
pub const AI_NUMERICSERV: crate::c_int = 0x0008;
pub const AI_V4MAPPED: crate::c_int = 0x0010;
pub const AI_ALL: crate::c_int = 0x0020;
pub const AI_ADDRCONFIG: crate::c_int = 0x0040;

pub const EAI_ADDRFAMILY: crate::c_int = 1;
pub const EAI_AGAIN: crate::c_int = 2;
pub const EAI_BADFLAGS: crate::c_int = 3;
pub const EAI_FAIL: crate::c_int = 4;
pub const EAI_FAMILY: crate::c_int = 5;
pub const EAI_MEMORY: crate::c_int = 6;
pub const EAI_NODATA: crate::c_int = 7;
pub const EAI_NONAME: crate::c_int = 8;
pub const EAI_SERVICE: crate::c_int = 9;
pub const EAI_SOCKTYPE: crate::c_int = 10;
pub const EAI_SYSTEM: crate::c_int = 11;
pub const EAI_OVERFLOW: crate::c_int = 12;

pub const NI_MAXHOST: crate::c_int = 1025;
pub const NI_MAXSERV: crate::c_int = 32;
pub const NI_NUMERICHOST: crate::c_int = 1;
pub const NI_NUMERICSERV: crate::c_int = 2;
pub const NI_NAMEREQD: crate::c_int = 0x0008;
pub const NI_NOFQDN: crate::c_int = 0x0004;
pub const NI_DGRAM: crate::c_int = 0x0010;

// netinet/in.h
pub const IP_TTL: crate::c_int = 2;
pub const IPV6_UNICAST_HOPS: crate::c_int = 16;
pub const IPV6_MULTICAST_IF: crate::c_int = 17;
pub const IPV6_MULTICAST_HOPS: crate::c_int = 18;
pub const IPV6_MULTICAST_LOOP: crate::c_int = 19;
pub const IPV6_ADD_MEMBERSHIP: crate::c_int = 20;
pub const IPV6_DROP_MEMBERSHIP: crate::c_int = 21;
pub const IPV6_V6ONLY: crate::c_int = 26;
pub const IP_MULTICAST_IF: crate::c_int = 32;
pub const IP_MULTICAST_TTL: crate::c_int = 33;
pub const IP_MULTICAST_LOOP: crate::c_int = 34;
pub const IP_ADD_MEMBERSHIP: crate::c_int = 35;
pub const IP_DROP_MEMBERSHIP: crate::c_int = 36;

// netinet/tcp.h
pub const TCP_NODELAY: crate::c_int = 1;
pub const TCP_KEEPIDLE: crate::c_int = 1;

// poll.h
pub const POLLIN: crate::c_short = 0x001;
pub const POLLPRI: crate::c_short = 0x002;
pub const POLLOUT: crate::c_short = 0x004;
pub const POLLERR: crate::c_short = 0x008;
pub const POLLHUP: crate::c_short = 0x010;
pub const POLLNVAL: crate::c_short = 0x020;

// pthread.h
pub const PTHREAD_MUTEX_NORMAL: crate::c_int = 0;
pub const PTHREAD_MUTEX_RECURSIVE: crate::c_int = 1;
pub const PTHREAD_COND_INITIALIZER: pthread_cond_t = pthread_cond_t {
    __mutex: 0 as *mut crate::c_void,
    __value: 0,
    __clockid: CLOCK_MONOTONIC_COARSE,
};
pub const PTHREAD_MUTEX_INITIALIZER: pthread_mutex_t = pthread_mutex_t {
    __lock: 0,
    __owner: 0,
    __level: 0,
    __type: 1,
};
pub const PTHREAD_RWLOCK_INITIALIZER: crate::pthread_rwlock_t = 0;
pub const PTHREAD_STACK_MIN: crate::size_t = 4096;

// signal.h
pub const SIG_BLOCK: crate::c_int = 0;
pub const SIG_UNBLOCK: crate::c_int = 1;
pub const SIG_SETMASK: crate::c_int = 2;
pub const SIGHUP: crate::c_int = 1;
pub const SIGINT: crate::c_int = 2;
pub const SIGQUIT: crate::c_int = 3;
pub const SIGILL: crate::c_int = 4;
pub const SIGTRAP: crate::c_int = 5;
pub const SIGABRT: crate::c_int = 6;
pub const SIGBUS: crate::c_int = 7;
pub const SIGFPE: crate::c_int = 8;
pub const SIGKILL: crate::c_int = 9;
pub const SIGUSR1: crate::c_int = 10;
pub const SIGSEGV: crate::c_int = 11;
pub const SIGUSR2: crate::c_int = 12;
pub const SIGPIPE: crate::c_int = 13;
pub const SIGALRM: crate::c_int = 14;
pub const SIGTERM: crate::c_int = 15;
pub const SIGSTKFLT: crate::c_int = 16;
pub const SIGCHLD: crate::c_int = 17;
pub const SIGCONT: crate::c_int = 18;
pub const SIGSTOP: crate::c_int = 19;
pub const SIGTSTP: crate::c_int = 20;
pub const SIGTTIN: crate::c_int = 21;
pub const SIGTTOU: crate::c_int = 22;
pub const SIGURG: crate::c_int = 23;
pub const SIGXCPU: crate::c_int = 24;
pub const SIGXFSZ: crate::c_int = 25;
pub const SIGVTALRM: crate::c_int = 26;
pub const SIGPROF: crate::c_int = 27;
pub const SIGWINCH: crate::c_int = 28;
pub const SIGIO: crate::c_int = 29;
pub const SIGPWR: crate::c_int = 30;
pub const SIGSYS: crate::c_int = 31;
pub const NSIG: crate::c_int = 32;

pub const SA_NOCLDSTOP: crate::c_ulong = 0x00000001;
pub const SA_NOCLDWAIT: crate::c_ulong = 0x00000002;
pub const SA_SIGINFO: crate::c_ulong = 0x00000004;
pub const SA_RESTORER: crate::c_ulong = 0x04000000;
pub const SA_ONSTACK: crate::c_ulong = 0x08000000;
pub const SA_RESTART: crate::c_ulong = 0x10000000;
pub const SA_NODEFER: crate::c_ulong = 0x40000000;
pub const SA_RESETHAND: crate::c_ulong = 0x80000000;

// sys/file.h
pub const LOCK_SH: crate::c_int = 1;
pub const LOCK_EX: crate::c_int = 2;
pub const LOCK_NB: crate::c_int = 4;
pub const LOCK_UN: crate::c_int = 8;

// sys/epoll.h
pub const EPOLL_CLOEXEC: crate::c_int = 0x0100_0000;
pub const EPOLL_CTL_ADD: crate::c_int = 1;
pub const EPOLL_CTL_DEL: crate::c_int = 2;
pub const EPOLL_CTL_MOD: crate::c_int = 3;
pub const EPOLLIN: crate::c_int = 1;
pub const EPOLLPRI: crate::c_int = 0;
pub const EPOLLOUT: crate::c_int = 2;
pub const EPOLLRDNORM: crate::c_int = 0;
pub const EPOLLNVAL: crate::c_int = 0;
pub const EPOLLRDBAND: crate::c_int = 0;
pub const EPOLLWRNORM: crate::c_int = 0;
pub const EPOLLWRBAND: crate::c_int = 0;
pub const EPOLLMSG: crate::c_int = 0;
pub const EPOLLERR: crate::c_int = 0;
pub const EPOLLHUP: crate::c_int = 0;
pub const EPOLLRDHUP: crate::c_int = 0;
pub const EPOLLEXCLUSIVE: crate::c_int = 0;
pub const EPOLLWAKEUP: crate::c_int = 0;
pub const EPOLLONESHOT: crate::c_int = 0;
pub const EPOLLET: crate::c_int = 0;

// sys/stat.h
pub const S_IFMT: u16 = 0o0_170_000;
pub const S_IFDIR: u16 = 0o040_000;
pub const S_IFCHR: u16 = 0o020_000;
pub const S_IFBLK: u16 = 0o060_000;
pub const S_IFREG: u16 = 0o100_000;
pub const S_IFIFO: u16 = 0o010_000;
pub const S_IFLNK: u16 = 0o120_000;
pub const S_IFSOCK: u16 = 0o140_000;
pub const S_IRWXU: u16 = 0o0_700;
pub const S_IRUSR: u16 = 0o0_400;
pub const S_IWUSR: u16 = 0o0_200;
pub const S_IXUSR: u16 = 0o0_100;
pub const S_IRWXG: u16 = 0o0_070;
pub const S_IRGRP: u16 = 0o0_040;
pub const S_IWGRP: u16 = 0o0_020;
pub const S_IXGRP: u16 = 0o0_010;
pub const S_IRWXO: u16 = 0o0_007;
pub const S_IROTH: u16 = 0o0_004;
pub const S_IWOTH: u16 = 0o0_002;
pub const S_IXOTH: u16 = 0o0_001;

pub const UTIME_OMIT: c_long = -1;
pub const UTIME_NOW: c_long = -2;

// stdlib.h
pub const EXIT_SUCCESS: crate::c_int = 0;
pub const EXIT_FAILURE: crate::c_int = 1;

// sys/ioctl.h
pub const FIONBIO: crate::c_ulong = 40;
pub const FIOCLEX: crate::c_ulong = 0x5451;
pub const TCGETS: crate::c_ulong = 2;
pub const TCSETS: crate::c_ulong = 3;
pub const TCFLSH: crate::c_ulong = 4;
pub const TIOCGPGRP: crate::c_ulong = 0;
pub const TIOCSPGRP: crate::c_ulong = 1;
pub const TIOCGWINSZ: crate::c_ulong = 7;
pub const TIOCSWINSZ: crate::c_ulong = 11;

// sys/mman.h
pub const PROT_NONE: crate::c_int = 0x0000;
pub const PROT_READ: crate::c_int = 0x0001;
pub const PROT_WRITE: crate::c_int = 0x0002;
pub const PROT_EXEC: crate::c_int = 0x0004;

pub const MAP_FILE: crate::c_int = 0x0000;
pub const MAP_SHARED: crate::c_int = 0x0001;
pub const MAP_PRIVATE: crate::c_int = 0x0002;
pub const MAP_ANON: crate::c_int = 0x0020;
pub const MAP_ANONYMOUS: crate::c_int = MAP_ANON;
pub const MAP_FIXED: crate::c_int = 0x0010;
pub const MAP_STACK: crate::c_int = 0x0040;
pub const MAP_NORESERVE: crate::c_int = 0x0080;
pub const MAP_RANDOMIZED: crate::c_int = 0x0100;
pub const MAP_PURGEABLE: crate::c_int = 0x0200;
pub const MAP_FIXED_NOREPLACE: crate::c_int = 0x0400;
pub const MAP_FAILED: *mut crate::c_void = !0 as _;

pub const MADV_NORMAL: crate::c_int = 0x0000;
pub const MADV_SET_VOLATILE: crate::c_int = 0x0001;
pub const MADV_SET_NONVOLATILE: crate::c_int = 0x0002;
pub const MADV_DONTNEED: crate::c_int = 0x0003;
pub const MADV_WILLNEED: crate::c_int = 0x0004;
pub const MADV_SEQUENTIAL: crate::c_int = 0x0005;
pub const MADV_RANDOM: crate::c_int = 0x0006;

pub const MS_SYNC: crate::c_int = 0x0001;
pub const MS_ASYNC: crate::c_int = 0x0002;
pub const MS_INVALIDATE: crate::c_int = 0x0004;

// sys/select.h
pub const FD_SETSIZE: usize = 1024;

// sys/socket.h
pub const AF_INET: crate::c_int = 2;
pub const AF_INET6: crate::c_int = 3;
pub const AF_UNIX: crate::c_int = 1;
pub const AF_UNSPEC: crate::c_int = 0;
pub const PF_INET: crate::c_int = AF_INET;
pub const PF_INET6: crate::c_int = AF_INET6;
pub const PF_UNIX: crate::c_int = AF_UNIX;
pub const PF_UNSPEC: crate::c_int = AF_UNSPEC;
pub const MSG_TRUNC: crate::c_int = 0x1;
pub const MSG_CTRUNC: crate::c_int = 0x2;
pub const MSG_PEEK: crate::c_int = 0x4;
pub const MSG_OOB: crate::c_int = 0x8;
pub const MSG_DONTROUTE: crate::c_int = 0x10;
pub const MSG_WAITALL: crate::c_int = 0x20;

// FIXME: Not implemented on SerenityOS
pub const MSG_EOR: crate::c_int = 128;

pub const SHUT_RD: crate::c_int = 1;
pub const SHUT_WR: crate::c_int = 2;
pub const SHUT_RDWR: crate::c_int = 3;

pub const SO_DEBUG: crate::c_int = 1;
pub const SO_REUSEADDR: crate::c_int = 2;
pub const SO_TYPE: crate::c_int = 3;
pub const SO_ERROR: crate::c_int = 4;
pub const SO_DONTROUTE: crate::c_int = 5;
pub const SO_BROADCAST: crate::c_int = 6;
pub const SO_SNDBUF: crate::c_int = 7;
pub const SO_RCVBUF: crate::c_int = 8;
pub const SO_KEEPALIVE: crate::c_int = 9;
pub const SO_OOBINLINE: crate::c_int = 10;
pub const SO_NO_CHECK: crate::c_int = 11;
pub const SO_PRIORITY: crate::c_int = 12;
pub const SO_LINGER: crate::c_int = 13;
pub const SO_BSDCOMPAT: crate::c_int = 14;
pub const SO_REUSEPORT: crate::c_int = 15;
pub const SO_PASSCRED: crate::c_int = 16;
pub const SO_PEERCRED: crate::c_int = 17;
pub const SO_RCVLOWAT: crate::c_int = 18;
pub const SO_SNDLOWAT: crate::c_int = 19;
pub const SO_RCVTIMEO: crate::c_int = 20;
pub const SO_SNDTIMEO: crate::c_int = 21;
pub const SO_ACCEPTCONN: crate::c_int = 30;
pub const SO_PEERSEC: crate::c_int = 31;
pub const SO_SNDBUFFORCE: crate::c_int = 32;
pub const SO_RCVBUFFORCE: crate::c_int = 33;
pub const SO_PROTOCOL: crate::c_int = 38;
pub const SO_DOMAIN: crate::c_int = 39;

pub const SOCK_STREAM: crate::c_int = 1;
pub const SOCK_DGRAM: crate::c_int = 2;
pub const SOCK_NONBLOCK: crate::c_int = 0o4_000;
pub const SOCK_CLOEXEC: crate::c_int = 0o2_000_000;
pub const SOCK_SEQPACKET: crate::c_int = 5;
pub const SOL_SOCKET: crate::c_int = 1;

// sys/termios.h
pub const VEOF: usize = 0;
pub const VEOL: usize = 1;
pub const VEOL2: usize = 2;
pub const VERASE: usize = 3;
pub const VWERASE: usize = 4;
pub const VKILL: usize = 5;
pub const VREPRINT: usize = 6;
pub const VSWTC: usize = 7;
pub const VINTR: usize = 8;
pub const VQUIT: usize = 9;
pub const VSUSP: usize = 10;
pub const VSTART: usize = 12;
pub const VSTOP: usize = 13;
pub const VLNEXT: usize = 14;
pub const VDISCARD: usize = 15;
pub const VMIN: usize = 16;
pub const VTIME: usize = 17;
pub const NCCS: usize = 32;

pub const IGNBRK: crate::tcflag_t = 0o000_001;
pub const BRKINT: crate::tcflag_t = 0o000_002;
pub const IGNPAR: crate::tcflag_t = 0o000_004;
pub const PARMRK: crate::tcflag_t = 0o000_010;
pub const INPCK: crate::tcflag_t = 0o000_020;
pub const ISTRIP: crate::tcflag_t = 0o000_040;
pub const INLCR: crate::tcflag_t = 0o000_100;
pub const IGNCR: crate::tcflag_t = 0o000_200;
pub const ICRNL: crate::tcflag_t = 0o000_400;
pub const IXON: crate::tcflag_t = 0o001_000;
pub const IXOFF: crate::tcflag_t = 0o002_000;

pub const OPOST: crate::tcflag_t = 0o000_001;
pub const ONLCR: crate::tcflag_t = 0o000_002;
pub const OLCUC: crate::tcflag_t = 0o000_004;
pub const OCRNL: crate::tcflag_t = 0o000_010;
pub const ONOCR: crate::tcflag_t = 0o000_020;
pub const ONLRET: crate::tcflag_t = 0o000_040;
pub const OFILL: crate::tcflag_t = 0o0000_100;
pub const OFDEL: crate::tcflag_t = 0o0000_200;

pub const B0: speed_t = 0o000_000;
pub const B50: speed_t = 0o000_001;
pub const B75: speed_t = 0o000_002;
pub const B110: speed_t = 0o000_003;
pub const B134: speed_t = 0o000_004;
pub const B150: speed_t = 0o000_005;
pub const B200: speed_t = 0o000_006;
pub const B300: speed_t = 0o000_007;
pub const B600: speed_t = 0o000_010;
pub const B1200: speed_t = 0o000_011;
pub const B1800: speed_t = 0o000_012;
pub const B2400: speed_t = 0o000_013;
pub const B4800: speed_t = 0o000_014;
pub const B9600: speed_t = 0o000_015;
pub const B19200: speed_t = 0o000_016;
pub const B38400: speed_t = 0o000_017;

pub const B57600: speed_t = 0o0_020;
pub const B115200: speed_t = 0o0_021;
pub const B230400: speed_t = 0o0_022;
pub const B460800: speed_t = 0o0_023;
pub const B500000: speed_t = 0o0_024;
pub const B576000: speed_t = 0o0_025;
pub const B921600: speed_t = 0o0_026;
pub const B1000000: speed_t = 0o0_027;
pub const B1152000: speed_t = 0o0_030;
pub const B1500000: speed_t = 0o0_031;
pub const B2000000: speed_t = 0o0_032;
pub const B2500000: speed_t = 0o0_033;
pub const B3000000: speed_t = 0o0_034;
pub const B3500000: speed_t = 0o0_035;
pub const B4000000: speed_t = 0o0_036;

pub const CSIZE: crate::tcflag_t = 0o001_400;
pub const CS5: crate::tcflag_t = 0o000_000;
pub const CS6: crate::tcflag_t = 0o000_400;
pub const CS7: crate::tcflag_t = 0o001_000;
pub const CS8: crate::tcflag_t = 0o001_400;

pub const CSTOPB: crate::tcflag_t = 0o002_000;
pub const CREAD: crate::tcflag_t = 0o004_000;
pub const PARENB: crate::tcflag_t = 0o010_000;
pub const PARODD: crate::tcflag_t = 0o020_000;
pub const HUPCL: crate::tcflag_t = 0o040_000;

pub const CLOCAL: crate::tcflag_t = 0o0100000;

pub const ISIG: crate::tcflag_t = 0x0000_0080;
pub const ICANON: crate::tcflag_t = 0x0000_0100;
pub const ECHO: crate::tcflag_t = 0x0000_0008;
pub const ECHOE: crate::tcflag_t = 0x0000_0002;
pub const ECHOK: crate::tcflag_t = 0x0000_0004;
pub const ECHONL: crate::tcflag_t = 0x0000_0010;
pub const NOFLSH: crate::tcflag_t = 0x8000_0000;
pub const TOSTOP: crate::tcflag_t = 0x0040_0000;
pub const IEXTEN: crate::tcflag_t = 0x0000_0400;

pub const TCOOFF: crate::c_int = 0;
pub const TCOON: crate::c_int = 1;
pub const TCIOFF: crate::c_int = 2;
pub const TCION: crate::c_int = 3;

pub const TCIFLUSH: crate::c_int = 0;
pub const TCOFLUSH: crate::c_int = 1;
pub const TCIOFLUSH: crate::c_int = 2;

pub const TCSANOW: crate::c_int = 0;
pub const TCSADRAIN: crate::c_int = 1;
pub const TCSAFLUSH: crate::c_int = 2;

// sys/wait.h
pub const WNOHANG: crate::c_int = 1;
pub const WUNTRACED: crate::c_int = 2;

pub const WSTOPPED: crate::c_int = 2;
pub const WEXITED: crate::c_int = 4;
pub const WCONTINUED: crate::c_int = 8;
pub const WNOWAIT: crate::c_int = 0x0100_0000;

pub const __WNOTHREAD: crate::c_int = 0x2000_0000;
pub const __WALL: crate::c_int = 0x4000_0000;
#[allow(overflowing_literals)]
pub const __WCLONE: crate::c_int = 0x8000_0000;

// time.h
pub const CLOCK_REALTIME: crate::c_int = 0;
pub const CLOCK_MONOTONIC: crate::c_int = 1;
pub const CLOCK_MONOTONIC_COARSE: crate::c_int = 4;
pub const CLOCK_PROCESS_CPUTIME_ID: crate::clockid_t = 2;
pub const CLOCKS_PER_SEC: crate::clock_t = 1_000;

// unistd.h
// POSIX.1 {
pub const _SC_ARG_MAX: crate::c_int = 0;
pub const _SC_CHILD_MAX: crate::c_int = 1;
pub const _SC_CLK_TCK: crate::c_int = 2;
pub const _SC_NGROUPS_MAX: crate::c_int = 3;
pub const _SC_OPEN_MAX: crate::c_int = 4;
pub const _SC_STREAM_MAX: crate::c_int = 5;
pub const _SC_TZNAME_MAX: crate::c_int = 6;
// ...
pub const _SC_VERSION: crate::c_int = 29;
pub const _SC_PAGESIZE: crate::c_int = 30;
pub const _SC_PAGE_SIZE: crate::c_int = 30;
// ...
pub const _SC_RE_DUP_MAX: crate::c_int = 44;
// ...
pub const _SC_LOGIN_NAME_MAX: crate::c_int = 71;
pub const _SC_TTY_NAME_MAX: crate::c_int = 72;
// ...
pub const _SC_SYMLOOP_MAX: crate::c_int = 173;
// ...
pub const _SC_HOST_NAME_MAX: crate::c_int = 180;
// } POSIX.1

pub const F_OK: crate::c_int = 0;
pub const R_OK: crate::c_int = 4;
pub const W_OK: crate::c_int = 2;
pub const X_OK: crate::c_int = 1;

pub const SEEK_SET: crate::c_int = 0;
pub const SEEK_CUR: crate::c_int = 1;
pub const SEEK_END: crate::c_int = 2;
pub const STDIN_FILENO: crate::c_int = 0;
pub const STDOUT_FILENO: crate::c_int = 1;
pub const STDERR_FILENO: crate::c_int = 2;

pub const _PC_LINK_MAX: crate::c_int = 0;
pub const _PC_MAX_CANON: crate::c_int = 1;
pub const _PC_MAX_INPUT: crate::c_int = 2;
pub const _PC_NAME_MAX: crate::c_int = 3;
pub const _PC_PATH_MAX: crate::c_int = 4;
pub const _PC_PIPE_BUF: crate::c_int = 5;
pub const _PC_CHOWN_RESTRICTED: crate::c_int = 6;
pub const _PC_NO_TRUNC: crate::c_int = 7;
pub const _PC_VDISABLE: crate::c_int = 8;
pub const _PC_SYNC_IO: crate::c_int = 9;
pub const _PC_ASYNC_IO: crate::c_int = 10;
pub const _PC_PRIO_IO: crate::c_int = 11;
pub const _PC_SOCK_MAXBUF: crate::c_int = 12;
pub const _PC_FILESIZEBITS: crate::c_int = 13;
pub const _PC_REC_INCR_XFER_SIZE: crate::c_int = 14;
pub const _PC_REC_MAX_XFER_SIZE: crate::c_int = 15;
pub const _PC_REC_MIN_XFER_SIZE: crate::c_int = 16;
pub const _PC_REC_XFER_ALIGN: crate::c_int = 17;
pub const _PC_ALLOC_SIZE_MIN: crate::c_int = 18;
pub const _PC_SYMLINK_MAX: crate::c_int = 19;
pub const _PC_2_SYMLINKS: crate::c_int = 20;

pub const PRIO_PROCESS: crate::c_int = 0;
pub const PRIO_PGRP: crate::c_int = 1;
pub const PRIO_USER: crate::c_int = 2;

// wait.h
f! {
    pub unsafe fn FD_CLR(fd: crate::c_int, set: *mut fd_set) -> () {
        let fd = fd as usize;
        let size = core::mem::size_of_val(&(*set).fds_bits[0]) * 8;
        (*set).fds_bits[fd / size] &= !(1 << (fd % size));
        return
    }

    pub unsafe fn FD_ISSET(fd: crate::c_int, set: *const fd_set) -> bool {
        let fd = fd as usize;
        let size = core::mem::size_of_val(&(*set).fds_bits[0]) * 8;
        return ((*set).fds_bits[fd / size] & (1 << (fd % size))) != 0
    }

    pub unsafe fn FD_SET(fd: crate::c_int, set: *mut fd_set) -> () {
        let fd = fd as usize;
        let size = core::mem::size_of_val(&(*set).fds_bits[0]) * 8;
        (*set).fds_bits[fd / size] |= 1 << (fd % size);
        return
    }

    pub unsafe fn FD_ZERO(set: *mut fd_set) -> () {
        for slot in (*set).fds_bits.iter_mut() {
            *slot = 0;
        }
    }
}

f! {
    pub const safe fn WIFSTOPPED(status: crate::c_int) -> bool {
        (status & 0xff) == 0x7f
    }

    pub const safe fn WSTOPSIG(status: crate::c_int) -> crate::c_int {
        (status >> 8) & 0xff
    }

    pub const safe fn WIFCONTINUED(status: crate::c_int) -> bool {
        status == 0xffff
    }

    pub const safe fn WIFSIGNALED(status: crate::c_int) -> bool {
        ((status & 0x7f) + 1) as i8 >= 2
    }

    pub const safe fn WTERMSIG(status: crate::c_int) -> crate::c_int {
        status & 0x7f
    }

    pub const safe fn WIFEXITED(status: crate::c_int) -> bool {
        (status & 0x7f) == 0
    }

    pub const safe fn WEXITSTATUS(status: crate::c_int) -> crate::c_int {
        (status >> 8) & 0xff
    }

    pub const safe fn WCOREDUMP(status: crate::c_int) -> bool {
        (status & 0x80) != 0
    }
}

extern "C" {
    // errno.h
    pub fn __errno_location() -> *mut crate::c_int;
    pub fn strerror_r(errnum: crate::c_int, buf: *mut c_char, buflen: crate::size_t) -> crate::c_int;

    // unistd.h
    pub fn pipe2(fds: *mut crate::c_int, flags: crate::c_int) -> crate::c_int;
    pub fn pledge(promises: *const crate::c_char, execpromises: *const crate::c_char) -> crate::c_int;
    pub fn unveil(path: *const crate::c_char, permissions: *const crate::c_char) -> crate::c_int;

    // stdlib.h
    pub fn arc4random_buf(buffer: *mut crate::c_void, size: crate::size_t);

    // malloc.h
    pub fn memalign(align: crate::size_t, size: crate::size_t) -> *mut crate::c_void;

    pub fn setgroups(ngroups: crate::c_int, ptr: *const crate::gid_t) -> crate::c_int;

    // netdb.h
    pub fn getnameinfo(
        addr: *const crate::sockaddr,
        addrlen: crate::socklen_t,
        host: *mut crate::c_char,
        hostlen: crate::socklen_t,
        serv: *mut crate::c_char,
        servlen: crate::socklen_t,
        flags: crate::c_int,
    ) -> crate::c_int;

    // pthread.h
    pub fn pthread_atfork(
        prepare: Option<unsafe extern "C" fn()>,
        parent: Option<unsafe extern "C" fn()>,
        child: Option<unsafe extern "C" fn()>,
    ) -> crate::c_int;
    pub fn pthread_create(
        tid: *mut crate::pthread_t,
        attr: *const crate::pthread_attr_t,
        start: extern "C" fn(*mut crate::c_void) -> *mut crate::c_void,
        arg: *mut crate::c_void,
    ) -> crate::c_int;
    pub fn pthread_condattr_setclock(
        attr: *mut pthread_condattr_t,
        clock_id: crate::clockid_t,
    ) -> crate::c_int;
    pub fn pthread_setname_np(thread: crate::pthread_t, name: *const crate::c_char) -> crate::c_int;

    // pwd.h
    pub fn getpwuid_r(
        uid: crate::uid_t,
        pwd: *mut passwd,
        buf: *mut crate::c_char,
        buflen: crate::size_t,
        result: *mut *mut passwd,
    ) -> crate::c_int;

    // serenity.h
    pub fn anon_create(size: crate::size_t, options: crate::c_int) -> crate::c_int;

    // signal.h
    pub fn pthread_sigmask(
        how: crate::c_int,
        set: *const crate::sigset_t,
        oldset: *mut crate::sigset_t,
    ) -> crate::c_int;
    pub fn pthread_cancel(thread: crate::pthread_t) -> crate::c_int;
    pub fn pthread_kill(thread: crate::pthread_t, sig: crate::c_int) -> crate::c_int;

    // sys/epoll.h
    pub fn epoll_create(size: crate::c_int) -> crate::c_int;
    pub fn epoll_create1(flags: crate::c_int) -> crate::c_int;
    pub fn epoll_wait(
        epfd: crate::c_int,
        events: *mut crate::epoll_event,
        maxevents: crate::c_int,
        timeout: crate::c_int,
    ) -> crate::c_int;
    pub fn epoll_ctl(epfd: crate::c_int, op: crate::c_int, fd: crate::c_int, event: *mut crate::epoll_event)
        -> crate::c_int;

    // sys/ioctl.h
    pub fn ioctl(fd: crate::c_int, request: crate::c_ulong, ...) -> crate::c_int;

    // sys/mman.h
    pub fn mremap(old_addr: *mut crate::c_void, old_size: crate::size_t, new_size: crate::size_t, flags: crate::c_int) -> crate::c_int;
    pub fn msync(addr: *mut crate::c_void, len: crate::size_t, flags: crate::c_int) -> crate::c_int;
    pub fn mprotect(addr: *mut crate::c_void, len: crate::size_t, prot: crate::c_int) -> crate::c_int;
    pub fn madvise(addr: *mut crate::c_void, len: crate::size_t, advice: crate::c_int) -> crate::c_int;
    pub fn posix_madvise(addr: *mut crate::c_void, len: crate::size_t, advice: crate::c_int) -> crate::c_int;
    pub fn shm_open(name: *const c_char, oflag: crate::c_int, mode: mode_t) -> crate::c_int;
    pub fn shm_unlink(name: *const crate::c_char) -> crate::c_int;

    // sys/resource.h
    pub fn getrlimit(resource: crate::c_int, rlim: *mut crate::rlimit) -> crate::c_int;
    pub fn setrlimit(resource: crate::c_int, rlim: *const crate::rlimit) -> crate::c_int;

    // sys/socket.h
    pub fn bind(socket: crate::c_int, address: *const crate::sockaddr, address_len: crate::socklen_t) -> crate::c_int;
    pub fn recvfrom(
        socket: crate::c_int,
        buf: *mut crate::c_void,
        len: crate::size_t,
        flags: crate::c_int,
        addr: *mut crate::sockaddr,
        addrlen: *mut crate::socklen_t,
    ) -> crate::ssize_t;
    pub fn sendfd(sockfd: crate::c_int, fd: crate::c_int) -> crate::c_int;
    pub fn recvfd(sockfd: crate::c_int, options: crate::c_int) -> crate::c_int;

    // sys/stat.h
    pub fn futimens(fd: crate::c_int, times: *const crate::timespec) -> crate::c_int;

    // sys/uio.h
    pub fn readv(fd: crate::c_int, iov: *const crate::iovec, iovcnt: crate::c_int) -> crate::ssize_t;
    pub fn writev(fd: crate::c_int, iov: *const crate::iovec, iovcnt: crate::c_int) -> crate::ssize_t;

    // sys/utsname.h
    pub fn uname(utsname: *mut utsname) -> crate::c_int;

    // time.h
    pub fn gettimeofday(tp: *mut crate::timeval, tz: *mut crate::timezone) -> crate::c_int;
    pub fn clock_gettime(clk_id: crate::clockid_t, tp: *mut crate::timespec) -> crate::c_int;

    // link.h
    pub fn dl_iterate_phdr(
        callback: Option<
            unsafe extern "C" fn(
                info: *mut dl_phdr_info,
                size: usize,
                data: *mut crate::c_void,
            ) -> crate::c_int,
        >,
        data: *mut crate::c_void,
    ) -> crate::c_int;

}

cfg_if! {
    if #[cfg(feature = "extra_traits")] {
        impl PartialEq for dirent {
            fn eq(&self, other: &dirent) -> bool {
                self.d_ino == other.d_ino
                    && self.d_off == other.d_off
                    && self.d_reclen == other.d_reclen
                    && self.d_type == other.d_type
                    && self
                    .d_name
                    .iter()
                    .zip(other.d_name.iter())
                    .all(|(a,b)| a == b)
            }
        }

        impl Eq for dirent {}

        // (Debug for dirent comes from the struct macro in this libc version)

        impl core::hash::Hash for dirent {
            fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
                self.d_ino.hash(state);
                self.d_off.hash(state);
                self.d_reclen.hash(state);
                self.d_type.hash(state);
                self.d_name.hash(state);
            }
        }

        impl PartialEq for sockaddr_un {
            fn eq(&self, other: &sockaddr_un) -> bool {
                self.sun_family == other.sun_family
                    && self
                    .sun_path
                    .iter()
                    .zip(other.sun_path.iter())
                    .all(|(a,b)| a == b)
            }
        }

        impl Eq for sockaddr_un {}

        // (Debug for sockaddr_un comes from the struct macro in this libc version)

        impl core::hash::Hash for sockaddr_un {
            fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
                self.sun_family.hash(state);
                self.sun_path.hash(state);
            }
        }

        impl PartialEq for sockaddr_storage {
            fn eq(&self, other: &sockaddr_storage) -> bool {
                self.ss_family == other.ss_family
                    && self.__ss_align == self.__ss_align
                    && self
                    .__ss_padding
                    .iter()
                    .zip(other.__ss_padding.iter())
                    .all(|(a,b)| a == b)
            }
        }

        impl Eq for sockaddr_storage {}

        // (Debug for sockaddr_storage comes from the struct macro in this libc version)

        impl core::hash::Hash for sockaddr_storage {
            fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
                self.ss_family.hash(state);
                self.__ss_padding.hash(state);
                self.__ss_align.hash(state);
            }
        }

        impl PartialEq for utsname {
            fn eq(&self, other: &utsname) -> bool {
                self.sysname
                    .iter()
                    .zip(other.sysname.iter())
                    .all(|(a, b)| a == b)
                    && self
                    .nodename
                    .iter()
                    .zip(other.nodename.iter())
                    .all(|(a, b)| a == b)
                    && self
                    .release
                    .iter()
                    .zip(other.release.iter())
                    .all(|(a, b)| a == b)
                    && self
                    .version
                    .iter()
                    .zip(other.version.iter())
                    .all(|(a, b)| a == b)
                    && self
                    .machine
                    .iter()
                    .zip(other.machine.iter())
                    .all(|(a, b)| a == b)
                    && self
                    .domainname
                    .iter()
                    .zip(other.domainname.iter())
                    .all(|(a, b)| a == b)
            }
        }

        impl Eq for utsname {}

        // (Debug for utsname comes from the struct macro in this libc version)

        impl core::hash::Hash for utsname {
            fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
                self.sysname.hash(state);
                self.nodename.hash(state);
                self.release.hash(state);
                self.version.hash(state);
                self.machine.hash(state);
                self.domainname.hash(state);
            }
        }
    }
}
