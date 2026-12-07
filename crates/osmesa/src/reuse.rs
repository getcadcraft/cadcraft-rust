//! An allocator that keeps large blocks instead of giving them back.
//!
//! Measured in the SerenityOS guest (`ports/serenity/softgl/tests/alloctime.c`): a fresh 4 MB block, touched and freed, costs
//! 20.6 ms there against 0.13 ms on the Linux host, while refilling a block that is already mapped costs 0.02 ms.
//! A frame of the interface allocates several frame-sized blocks (the read-back, the image, staging buffers), each
//! the same size as the frame before, so a freed large block is kept and handed to the next request of that size.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, Ordering};

/// Blocks of at least this many bytes are kept.
const LARGE: usize = 128 * 1024;
const SLOTS: usize = 32;
/// At most this many bytes are held in kept blocks.
const HELD_MAX: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Slot {
    ptr: *mut u8,
    size: usize,
    align: usize,
}

struct Pool {
    slots: [Slot; SLOTS],
    held: usize,
    next: usize,
}

struct Locked {
    busy: AtomicBool,
    pool: std::cell::UnsafeCell<Pool>,
}
// SAFETY: the pool is only touched while `busy` is held.
unsafe impl Sync for Locked {}

static POOL: Locked = Locked {
    busy: AtomicBool::new(false),
    pool: std::cell::UnsafeCell::new(Pool { slots: [Slot { ptr: std::ptr::null_mut(), size: 0, align: 0 }; SLOTS], held: 0, next: 0 }),
};

fn with_pool<R>(f: impl FnOnce(&mut Pool) -> R) -> R {
    while POOL.busy.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        std::hint::spin_loop();
    }
    // SAFETY: `busy` is held, so this is the only reference; `f` does not allocate.
    let r = f(unsafe { &mut *POOL.pool.get() });
    POOL.busy.store(false, Ordering::Release);
    r
}

fn take(layout: Layout) -> *mut u8 {
    with_pool(|p| {
        for s in &mut p.slots {
            if !s.ptr.is_null() && s.size == layout.size() && s.align == layout.align() {
                let ptr = s.ptr;
                s.ptr = std::ptr::null_mut();
                p.held -= s.size;
                return ptr;
            }
        }
        std::ptr::null_mut()
    })
}

/// Use as `#[global_allocator] static A: cc_osmesa::ReuseLarge = cc_osmesa::ReuseLarge;`.
#[derive(Debug)]
pub struct ReuseLarge;

// SAFETY: small requests go straight to the system allocator; a large block is only ever handed out again for a
// request of exactly its size and alignment, after its previous owner freed it.
unsafe impl GlobalAlloc for ReuseLarge {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() >= LARGE {
            let p = take(layout);
            if !p.is_null() {
                return p;
            }
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if layout.size() >= LARGE {
            let p = take(layout);
            if !p.is_null() {
                // SAFETY: `p` is a block of layout.size() bytes that nobody else holds.
                unsafe { std::ptr::write_bytes(p, 0, layout.size()) };
                return p;
            }
        }
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if layout.size() >= LARGE {
            // keep it; if the pool is full, the block that has waited longest goes back to the system instead
            let this = Slot { ptr, size: layout.size(), align: layout.align() };
            let evicted = with_pool(|p| {
                if this.size > HELD_MAX {
                    return Some(this);
                }
                let empty = p.slots.iter().position(|s| s.ptr.is_null());
                let (at, out) = match empty {
                    Some(i) if p.held + this.size <= HELD_MAX => (i, None),
                    _ => {
                        let Some(j) = (0..SLOTS).map(|k| (p.next + k) % SLOTS).find(|&j| !p.slots[j].ptr.is_null()) else {
                            return Some(this);
                        };
                        let old = p.slots[j];
                        if p.held - old.size + this.size > HELD_MAX {
                            return Some(this); // still over the limit: do not keep the new block
                        }
                        p.held -= old.size;
                        p.next = (j + 1) % SLOTS;
                        (j, Some(old))
                    }
                };
                p.slots[at] = this;
                p.held += this.size;
                out
            });
            if let Some(s) = evicted
                && let Ok(l) = Layout::from_size_align(s.size, s.align)
            {
                unsafe { System.dealloc(s.ptr, l) };
            }
            return;
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}
