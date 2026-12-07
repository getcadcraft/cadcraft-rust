//! SerenityOS: `getentropy` from LibC (limited to 256 bytes per call, so chunks).
use core::mem::MaybeUninit;

use crate::Error;

unsafe extern "C" {
    fn getentropy(buf: *mut u8, len: usize) -> i32;
}

pub fn fill_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    for chunk in dest.chunks_mut(256) {
        // SAFETY: `chunk` is valid for writes of `chunk.len()` bytes; `getentropy` writes exactly that many
        // on success and returns non-zero otherwise.
        let rc = unsafe { getentropy(chunk.as_mut_ptr().cast::<u8>(), chunk.len()) };
        if rc != 0 {
            return Err(Error::UNEXPECTED);
        }
    }
    Ok(())
}

pub fn inner_u32() -> Result<u32, Error> {
    let mut b = [MaybeUninit::<u8>::uninit(); 4];
    fill_inner(&mut b)?;
    // SAFETY: `fill_inner` initialised every byte of `b`.
    Ok(u32::from_ne_bytes(unsafe { core::ptr::read(b.as_ptr().cast::<[u8; 4]>()) }))
}

pub fn inner_u64() -> Result<u64, Error> {
    let mut b = [MaybeUninit::<u8>::uninit(); 8];
    fill_inner(&mut b)?;
    // SAFETY: `fill_inner` initialised every byte of `b`.
    Ok(u64::from_ne_bytes(unsafe { core::ptr::read(b.as_ptr().cast::<[u8; 8]>()) }))
}
