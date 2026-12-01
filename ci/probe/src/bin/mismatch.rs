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

#[no_mangle]
pub unsafe extern "C" fn split_from_any(
    d: *mut u8,
    dn: usize,
    h: *const u8,
    hn: usize,
    t: *const u8,
    tn: usize,
) {
    let (d, h, t) = unsafe {
        (
            core::slice::from_raw_parts_mut(d, dn),
            core::slice::from_raw_parts(h, hn),
            core::slice::from_raw_parts(t, tn),
        )
    };
    tinyslice::copy_from_split(d, h, t);
}

#[no_mangle]
pub unsafe extern "C" fn split_to_any(
    h: *mut u16,
    hn: usize,
    t: *mut u16,
    tn: usize,
    s: *const u16,
    sn: usize,
) {
    let (h, t, s) = unsafe {
        (
            core::slice::from_raw_parts_mut(h, hn),
            core::slice::from_raw_parts_mut(t, tn),
            core::slice::from_raw_parts(s, sn),
        )
    };
    tinyslice::copy_to_split(h, t, s);
}

probe::keep!(cfs_any, uninit_any, split_from_any, split_to_any);
