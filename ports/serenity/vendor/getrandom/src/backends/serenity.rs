//! SerenityOS: `arc4random_buf` from LibC.
use core::mem::MaybeUninit;

use crate::Error;

unsafe extern "C" {
    fn arc4random_buf(buf: *mut core::ffi::c_void, len: usize);
}

// softgl spike: the PR's version called `getentropy`, which SerenityOS's LibC (e70c5343) neither declares nor
// exports, so any program that actually draws random bytes failed to link ("undefined symbol: getentropy").
// `arc4random_buf` is in LibC's stdlib.h, takes any length and cannot fail.
pub fn fill_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    // SAFETY: `dest` is valid for writes of `dest.len()` bytes; `arc4random_buf` writes exactly that many.
    unsafe { arc4random_buf(dest.as_mut_ptr().cast(), dest.len()) };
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
