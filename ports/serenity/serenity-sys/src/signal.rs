//! `signal.h`: signal numbers, `struct sigaction`, `sigset_t`.
#![allow(dead_code)]

use crate::types::{c_int, pid_t, size_t, uid_t};
use core::ffi::{c_char, c_void};

pub const SIGHUP: c_int = 1;
pub const SIGINT: c_int = 2;
pub const SIGQUIT: c_int = 3;
pub const SIGILL: c_int = 4;
pub const SIGTRAP: c_int = 5;
pub const SIGABRT: c_int = 6;
pub const SIGBUS: c_int = 7;
pub const SIGFPE: c_int = 8;
pub const SIGKILL: c_int = 9;
pub const SIGUSR1: c_int = 10;
pub const SIGSEGV: c_int = 11;
pub const SIGUSR2: c_int = 12;
pub const SIGPIPE: c_int = 13;
pub const SIGALRM: c_int = 14;
pub const SIGTERM: c_int = 15;
pub const SIGCHLD: c_int = 17;
pub const SIGCONT: c_int = 18;
pub const SIGSTOP: c_int = 19;
pub const SIGTSTP: c_int = 20;
pub const SIGTTIN: c_int = 21;
pub const SIGTTOU: c_int = 22;
pub const SIGWINCH: c_int = 28;
pub const SIGSYS: c_int = 31;

pub const SIG_DFL: usize = 0;
pub const SIG_IGN: usize = 1;
pub const SIG_ERR: usize = usize::MAX;

pub const SIG_BLOCK: c_int = 0;
pub const SIG_UNBLOCK: c_int = 1;
pub const SIG_SETMASK: c_int = 2;

pub const SA_NOCLDSTOP: c_int = 1;
pub const SA_NOCLDWAIT: c_int = 2;
pub const SA_SIGINFO: c_int = 4;
pub const SA_ONSTACK: c_int = 0x0800_0000;
pub const SA_RESTART: c_int = 0x1000_0000;
pub const SA_NODEFER: c_int = 0x4000_0000;
pub const SA_RESETHAND: c_int = 0x8000_0000_u32 as c_int;

pub const CLD_EXITED: c_int = 0;
pub const SS_ONSTACK: c_int = 1;
pub const SS_DISABLE: c_int = 2;
pub const MINSIGSTKSZ: size_t = 4096;
pub const SIGSTKSZ: size_t = 32768;

/// `sigset_t` is a `uint32_t` bitfield of signal numbers.
pub type sigset_t = u32;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct sigval {
    pub sival_ptr: *mut c_void,
}

/// `siginfo_t`, transcribed from `Kernel/API/POSIX/signal.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct siginfo_t {
    pub si_signo: c_int,
    pub si_code: c_int,
    pub si_errno: c_int,
    pub si_pid: pid_t,
    pub si_uid: uid_t,
    pub si_addr: *mut c_void,
    pub si_status: c_int,
    pub si_band: c_int,
    pub si_value: sigval,
}

pub type sighandler_fn = Option<extern "C" fn(c_int)>;
pub type sigaction_fn = Option<extern "C" fn(c_int, *mut siginfo_t, *mut c_void)>;

/// `struct sigaction`: a union of two handler shapes, then the mask and flags.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct sigaction {
    pub sa_handler: sighandler_fn,
    pub sa_mask: sigset_t,
    pub sa_flags: c_int,
}

/// `stack_t` for `sigaltstack`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct stack_t {
    pub ss_sp: *mut c_void,
    pub ss_flags: c_int,
    pub ss_size: size_t,
}

unsafe extern "C" {
    pub fn kill(pid: pid_t, sig: c_int) -> c_int;
    pub fn raise(sig: c_int) -> c_int;
    pub fn signal(sig: c_int, handler: sighandler_fn) -> sighandler_fn;
    pub fn sigaction(sig: c_int, act: *const sigaction, old: *mut sigaction) -> c_int;
    pub fn sigemptyset(set: *mut sigset_t) -> c_int;
    pub fn sigfillset(set: *mut sigset_t) -> c_int;
    pub fn sigaddset(set: *mut sigset_t, sig: c_int) -> c_int;
    pub fn sigdelset(set: *mut sigset_t, sig: c_int) -> c_int;
    pub fn sigismember(set: *const sigset_t, sig: c_int) -> c_int;
    pub fn sigprocmask(how: c_int, set: *const sigset_t, old: *mut sigset_t) -> c_int;
    pub fn pthread_sigmask(how: c_int, set: *const sigset_t, old: *mut sigset_t) -> c_int;
    pub fn sigaltstack(ss: *const stack_t, old: *mut stack_t) -> c_int;
    pub fn sigsuspend(set: *const sigset_t) -> c_int;
    pub fn sigpending(set: *mut sigset_t) -> c_int;
}

/// `NSIG` on SerenityOS: one past the highest signal number (32).
pub const NSIG: usize = 33;

/// A stable name for a signal number, for logs.
#[must_use]
pub fn signal_name(sig: c_int) -> &'static str {
    match sig {
        SIGHUP => "SIGHUP",
        SIGINT => "SIGINT",
        SIGQUIT => "SIGQUIT",
        SIGILL => "SIGILL",
        SIGTRAP => "SIGTRAP",
        SIGABRT => "SIGABRT",
        SIGBUS => "SIGBUS",
        SIGFPE => "SIGFPE",
        SIGKILL => "SIGKILL",
        SIGUSR1 => "SIGUSR1",
        SIGSEGV => "SIGSEGV",
        SIGUSR2 => "SIGUSR2",
        SIGPIPE => "SIGPIPE",
        SIGALRM => "SIGALRM",
        SIGTERM => "SIGTERM",
        SIGCHLD => "SIGCHLD",
        SIGCONT => "SIGCONT",
        SIGSTOP => "SIGSTOP",
        SIGTSTP => "SIGTSTP",
        SIGTTIN => "SIGTTIN",
        SIGTTOU => "SIGTTOU",
        SIGWINCH => "SIGWINCH",
        SIGSYS => "SIGSYS",
        _ => "SIG?",
    }
}

// Keep `c_char` referenced so the module compiles the same way on both targets.
const _: *const c_char = core::ptr::null();
