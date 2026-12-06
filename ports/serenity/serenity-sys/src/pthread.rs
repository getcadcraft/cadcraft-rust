//! `pthread.h`. `pthread_t` is a Tid (`int`), and the mutex/cond structs are 16 bytes.
#![allow(dead_code)]

use crate::fs::timespec;
use crate::types::{c_int, c_void, pthread_key_t, pthread_once_t, pthread_t, size_t};
use core::ffi::c_void as raw_void;

pub const PTHREAD_CREATE_JOINABLE: c_int = 0;
pub const PTHREAD_CREATE_DETACHED: c_int = 1;
pub const PTHREAD_MUTEX_NORMAL: c_int = 0;
pub const PTHREAD_MUTEX_RECURSIVE: c_int = 1;
pub const PTHREAD_PROCESS_PRIVATE: c_int = 0;
pub const PTHREAD_PROCESS_SHARED: c_int = 1;
pub const PTHREAD_KEYS_MAX: usize = 64;
pub const PTHREAD_ONCE_INIT: pthread_once_t = 0;

/// `struct __pthread_mutex_t { uint32_t lock; pthread_t owner; int level; int type; }` — 16 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct pthread_mutex_t {
    pub lock: u32,
    pub owner: pthread_t,
    pub level: c_int,
    pub type_: c_int,
}

/// `struct __pthread_cond_t { pthread_mutex_t* mutex; uint32_t value; int clockid; }` — 16 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct pthread_cond_t {
    pub mutex: *mut pthread_mutex_t,
    pub value: u32,
    pub clockid: c_int,
}

/// `typedef void* pthread_attr_t;`
pub type pthread_attr_t = *mut raw_void;
/// `typedef uint64_t pthread_rwlock_t;`
pub type pthread_rwlock_t = u64;

pub const PTHREAD_MUTEX_INITIALIZER: pthread_mutex_t = pthread_mutex_t { lock: 0, owner: 0, level: 0, type_: PTHREAD_MUTEX_NORMAL };

pub const PTHREAD_RECURSIVE_MUTEX_INITIALIZER_NP: pthread_mutex_t =
    pthread_mutex_t { lock: 0, owner: 0, level: 0, type_: PTHREAD_MUTEX_RECURSIVE };

pub const PTHREAD_COND_INITIALIZER: pthread_cond_t =
    pthread_cond_t { mutex: core::ptr::null_mut(), value: 0, clockid: crate::time::CLOCK_REALTIME_COARSE };

unsafe extern "C" {
    pub fn pthread_create(
        thread: *mut pthread_t,
        attr: *const pthread_attr_t,
        start: extern "C" fn(*mut raw_void) -> *mut raw_void,
        arg: *mut raw_void,
    ) -> c_int;
    pub fn pthread_join(thread: pthread_t, retval: *mut *mut raw_void) -> c_int;
    pub fn pthread_detach(thread: pthread_t) -> c_int;
    pub fn pthread_self() -> pthread_t;
    pub fn pthread_exit(retval: *mut raw_void) -> !;
    pub fn pthread_kill(thread: pthread_t, sig: c_int) -> c_int;

    pub fn pthread_mutex_init(m: *mut pthread_mutex_t, attr: *const c_void) -> c_int;
    pub fn pthread_mutex_destroy(m: *mut pthread_mutex_t) -> c_int;
    pub fn pthread_mutex_lock(m: *mut pthread_mutex_t) -> c_int;
    pub fn pthread_mutex_trylock(m: *mut pthread_mutex_t) -> c_int;
    pub fn pthread_mutex_unlock(m: *mut pthread_mutex_t) -> c_int;

    pub fn pthread_cond_init(c: *mut pthread_cond_t, attr: *const c_void) -> c_int;
    pub fn pthread_cond_destroy(c: *mut pthread_cond_t) -> c_int;
    pub fn pthread_cond_wait(c: *mut pthread_cond_t, m: *mut pthread_mutex_t) -> c_int;
    pub fn pthread_cond_timedwait(c: *mut pthread_cond_t, m: *mut pthread_mutex_t, abstime: *const timespec) -> c_int;
    pub fn pthread_cond_signal(c: *mut pthread_cond_t) -> c_int;
    pub fn pthread_cond_broadcast(c: *mut pthread_cond_t) -> c_int;

    pub fn pthread_once(once: *mut pthread_once_t, init: extern "C" fn()) -> c_int;
    pub fn pthread_key_create(key: *mut pthread_key_t, destructor: Option<extern "C" fn(*mut raw_void)>) -> c_int;
    pub fn pthread_key_delete(key: pthread_key_t) -> c_int;
    pub fn pthread_getspecific(key: pthread_key_t) -> *mut raw_void;
    pub fn pthread_setspecific(key: pthread_key_t, value: *const raw_void) -> c_int;

    pub fn pthread_attr_init(attr: *mut pthread_attr_t) -> c_int;
    pub fn pthread_attr_destroy(attr: *mut pthread_attr_t) -> c_int;
    pub fn pthread_attr_setdetachstate(attr: *mut pthread_attr_t, state: c_int) -> c_int;
    pub fn pthread_attr_setstacksize(attr: *mut pthread_attr_t, size: size_t) -> c_int;
    pub fn pthread_attr_setguardsize(attr: *mut pthread_attr_t, size: size_t) -> c_int;
}
