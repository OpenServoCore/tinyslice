//! Lengths the compiler cannot prove equal: the length check stays and
//! calls tinyslice's one cold panic function.
// The probes are only linked and disassembled, never called.
#![allow(clippy::missing_safety_doc)]
#![no_std]
#![no_main]

use core::mem::MaybeUninit;

use probe as _;

#[no_mangle]
pub unsafe extern "C" fn cfs_any(d: *mut u16, dn: usize, s: *const u16, sn: usize) {
    let (d, s) = unsafe {
        (
            core::slice::from_raw_parts_mut(d, dn),
            core::slice::from_raw_parts(s, sn),
        )
    };
    tinyslice::copy_from_slice(d, s);
}

#[no_mangle]
pub unsafe extern "C" fn uninit_any(d: *mut u8, dn: usize, s: *const u8, sn: usize) -> *const u8 {
    let d = unsafe { core::slice::from_raw_parts_mut(d.cast::<MaybeUninit<u8>>(), dn) };
    let s = unsafe { core::slice::from_raw_parts(s, sn) };
    tinyslice::copy_uninit(d, s).as_ptr()
}

probe::keep!(cfs_any, uninit_any);
