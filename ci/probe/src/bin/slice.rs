//! One function per tinyslice form, for ci/codegen_check.py. Every length
//! here is provably equal, so nothing in this program can panic. Names:
//! `<form>_<type>_<n>` with n = 1, 2, 3 (a constant count), `rt` (a
//! run-time count known to be 1..=3), `rt0` (known to be 0..=3) or `any`
//! (any run-time count). The capped copy is `cap_<type>_<max>_rt` (any
//! run-time count) and `cap_<type>_<max>_k<n>` (the constant count n). The
//! capped copy from two parts is `split_cap_<type>_<max>` on slices of any
//! length. The little-endian byte forms are `le_<form>_rt` (a run-time
//! count or slice length) and `le_<form>_4` (4 bytes). The ring read is
//! `ring_<n>_const` on a ring of constant length and `ring_<n>_rt` on a ring
//! of run-time length.
// The probes are only linked and disassembled, never called.
#![allow(clippy::missing_safety_doc)]
#![no_std]
#![no_main]

use core::mem::MaybeUninit;

use probe as _;

macro_rules! counted {
    ($t:ty, $c1:ident, $c2:ident, $c3:ident, $rt:ident, $rt0:ident, $any:ident,
     $f1:ident, $f2:ident, $f3:ident, $frt:ident,
     $s3:ident, $u3:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $c1(s: *const $t, d: *mut $t) {
            unsafe { tinyslice::copy_nonoverlapping(s, d, 1) }
        }
        #[no_mangle]
        pub unsafe extern "C" fn $c2(s: *const $t, d: *mut $t) {
            unsafe { tinyslice::copy_nonoverlapping(s, d, 2) }
        }
        #[no_mangle]
        pub unsafe extern "C" fn $c3(s: *const $t, d: *mut $t) {
            unsafe { tinyslice::copy_nonoverlapping(s, d, 3) }
        }
        #[no_mangle]
        pub unsafe extern "C" fn $rt(s: *const $t, d: *mut $t, n: usize) {
            if n.wrapping_sub(1) < 3 {
                unsafe { tinyslice::copy_nonoverlapping(s, d, n) }
            }
        }
        #[no_mangle]
        pub unsafe extern "C" fn $rt0(s: *const $t, d: *mut $t, n: usize) {
            if n <= 3 {
                unsafe { tinyslice::copy_nonoverlapping(s, d, n) }
            }
        }
        #[no_mangle]
        pub unsafe extern "C" fn $any(s: *const $t, d: *mut $t, n: usize) {
            unsafe { tinyslice::copy_nonoverlapping(s, d, n) }
        }
        #[no_mangle]
        pub extern "C" fn $f1(d: &mut [$t; 1], v: $t) {
            tinyslice::fill(d, v)
        }
        #[no_mangle]
        pub extern "C" fn $f2(d: &mut [$t; 2], v: $t) {
            tinyslice::fill(d, v)
        }
        #[no_mangle]
        pub extern "C" fn $f3(d: &mut [$t; 3], v: $t) {
            tinyslice::fill(d, v)
        }
        #[no_mangle]
        pub unsafe extern "C" fn $frt(d: *mut $t, n: usize, v: $t) {
            if n.wrapping_sub(1) < 3 {
                tinyslice::fill(unsafe { core::slice::from_raw_parts_mut(d, n) }, v)
            }
        }
        #[no_mangle]
        pub extern "C" fn $s3(d: &mut [$t; 3], s: &[$t; 3]) {
            tinyslice::copy_from_slice(d, s)
        }
        #[no_mangle]
        pub extern "C" fn $u3(d: &mut [MaybeUninit<$t>; 3], s: &[$t; 3]) -> *const $t {
            tinyslice::copy_uninit(d, s).as_ptr()
        }
    };
}

counted!(
    u8,
    copy_u8_1,
    copy_u8_2,
    copy_u8_3,
    copy_u8_rt,
    copy_u8_rt0,
    copy_u8_any,
    fill_u8_1,
    fill_u8_2,
    fill_u8_3,
    fill_u8_rt,
    cfs_u8_3,
    uninit_u8_3
);
counted!(
    u16,
    copy_u16_1,
    copy_u16_2,
    copy_u16_3,
    copy_u16_rt,
    copy_u16_rt0,
    copy_u16_any,
    fill_u16_1,
    fill_u16_2,
    fill_u16_3,
    fill_u16_rt,
    cfs_u16_3,
    uninit_u16_3
);
counted!(
    u32,
    copy_u32_1,
    copy_u32_2,
    copy_u32_3,
    copy_u32_rt,
    copy_u32_rt0,
    copy_u32_any,
    fill_u32_1,
    fill_u32_2,
    fill_u32_3,
    fill_u32_rt,
    cfs_u32_3,
    uninit_u32_3
);

macro_rules! capped {
    ($t:ty, $max:literal, $rt:ident, [$($k:literal $kn:ident),*]) => {
        #[no_mangle]
        pub unsafe extern "C" fn $rt(s: *const $t, d: *mut $t, n: usize) {
            unsafe { tinyslice::copy_nonoverlapping_at_most::<$t, $max>(s, d, n) }
        }
        $(
            #[no_mangle]
            pub unsafe extern "C" fn $kn(s: *const $t, d: *mut $t) {
                unsafe { tinyslice::copy_nonoverlapping_at_most::<$t, $max>(s, d, $k) }
            }
        )*
    };
}

capped!(u8, 2, cap_u8_2_rt, [1 cap_u8_2_k1, 2 cap_u8_2_k2, 3 cap_u8_2_k3]);
capped!(u8, 3, cap_u8_3_rt, [1 cap_u8_3_k1, 3 cap_u8_3_k3, 5 cap_u8_3_k5]);
capped!(u8, 4, cap_u8_4_rt, [2 cap_u8_4_k2, 3 cap_u8_4_k3, 4 cap_u8_4_k4, 5 cap_u8_4_k5]);
capped!(u16, 2, cap_u16_2_rt, [1 cap_u16_2_k1, 3 cap_u16_2_k3]);
capped!(u16, 3, cap_u16_3_rt, [2 cap_u16_3_k2, 3 cap_u16_3_k3, 4 cap_u16_3_k4]);
capped!(u16, 4, cap_u16_4_rt, [3 cap_u16_4_k3, 4 cap_u16_4_k4, 6 cap_u16_4_k6]);
capped!(u32, 2, cap_u32_2_rt, [2 cap_u32_2_k2, 4 cap_u32_2_k4]);
capped!(u32, 3, cap_u32_3_rt, [1 cap_u32_3_k1, 3 cap_u32_3_k3]);
capped!(u32, 4, cap_u32_4_rt, [2 cap_u32_4_k2, 4 cap_u32_4_k4, 5 cap_u32_4_k5]);

/// The safe capped form on slices of any length.
#[no_mangle]
pub unsafe extern "C" fn cap_safe_u8_4(d: *mut u8, dn: usize, s: *const u8, sn: usize) -> usize {
    let (d, s) = unsafe {
        (
            core::slice::from_raw_parts_mut(d, dn),
            core::slice::from_raw_parts(s, sn),
        )
    };
    tinyslice::copy_at_most::<u8, 4>(d, s)
}

macro_rules! split_capped {
    ($t:ty, $max:literal, $name:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            d: *mut $t,
            dn: usize,
            h: *const $t,
            hn: usize,
            t: *const $t,
            tn: usize,
        ) -> usize {
            let (d, h, t) = unsafe {
                (
                    core::slice::from_raw_parts_mut(d, dn),
                    core::slice::from_raw_parts(h, hn),
                    core::slice::from_raw_parts(t, tn),
                )
            };
            tinyslice::copy_from_split_at_most::<$t, $max>(d, h, t)
        }
    };
}

split_capped!(u8, 4, split_cap_u8_4);
split_capped!(u8, 2, split_cap_u8_2);
split_capped!(u16, 3, split_cap_u16_3);
split_capped!(u32, 4, split_cap_u32_4);

/// A word gathered from a 1-byte head and a 3-byte tail.
#[no_mangle]
pub extern "C" fn split_cap_word(d: &mut [u8; 4], h: &[u8; 1], t: &[u8; 3]) -> usize {
    tinyslice::copy_from_split_at_most::<u8, 4>(d, h, t)
}

#[no_mangle]
pub unsafe extern "C" fn le_write_rt(d: *mut u8, v: u32, n: usize) {
    unsafe { tinyslice::write_le_bytes(d, v, n) }
}

#[no_mangle]
pub unsafe extern "C" fn le_write_4(d: *mut u8, v: u32) {
    unsafe { tinyslice::write_le_bytes(d, v, 4) }
}

#[no_mangle]
pub unsafe extern "C" fn le_read_rt(s: *const u8, n: usize) -> u32 {
    unsafe { tinyslice::read_le_bytes(s, n) }
}

#[no_mangle]
pub unsafe extern "C" fn le_read_4(s: *const u8) -> u32 {
    unsafe { tinyslice::read_le_bytes(s, 4) }
}

#[no_mangle]
pub unsafe extern "C" fn le_put_rt(d: *mut u8, dn: usize, v: u32) -> usize {
    tinyslice::put_le_bytes(unsafe { core::slice::from_raw_parts_mut(d, dn) }, v)
}

#[no_mangle]
pub unsafe extern "C" fn le_get_rt(s: *const u8, sn: usize) -> u32 {
    tinyslice::get_le_bytes(unsafe { core::slice::from_raw_parts(s, sn) })
}

#[no_mangle]
pub extern "C" fn ring_4_const(ring: &[u8; 512], at: usize) -> u32 {
    u32::from_le_bytes(tinyslice::ring_array(ring, at))
}

#[no_mangle]
pub extern "C" fn ring_2_const(ring: &[u8; 512], at: usize) -> u16 {
    u16::from_le_bytes(tinyslice::ring_array(ring, at))
}

#[no_mangle]
pub unsafe extern "C" fn ring_4_rt(r: *const u8, n: usize, at: usize) -> u32 {
    u32::from_le_bytes(tinyslice::ring_array(
        unsafe { core::slice::from_raw_parts(r, n) },
        at,
    ))
}

#[no_mangle]
pub unsafe extern "C" fn all_eq_u8(p: *const u8, n: usize, v: u8) -> bool {
    tinyslice::all_eq(unsafe { core::slice::from_raw_parts(p, n) }, v)
}

#[no_mangle]
pub unsafe extern "C" fn all_eq_i16(p: *const i16, n: usize, v: i16) -> bool {
    tinyslice::all_eq(unsafe { core::slice::from_raw_parts(p, n) }, v)
}

#[no_mangle]
pub unsafe extern "C" fn all_eq_u32(p: *const u32, n: usize, v: u32) -> bool {
    tinyslice::all_eq(unsafe { core::slice::from_raw_parts(p, n) }, v)
}

/// The whole cut to the sum of the parts: no length check remains.
#[no_mangle]
pub unsafe extern "C" fn split_from_same(
    d: *mut u8,
    h: *const u8,
    hn: usize,
    t: *const u8,
    tn: usize,
) {
    let (d, h, t) = unsafe {
        (
            core::slice::from_raw_parts_mut(d, hn + tn),
            core::slice::from_raw_parts(h, hn),
            core::slice::from_raw_parts(t, tn),
        )
    };
    tinyslice::copy_from_split(d, h, t)
}

#[no_mangle]
pub unsafe extern "C" fn split_to_same(h: *mut u8, hn: usize, t: *mut u8, tn: usize, s: *const u8) {
    let (h, t, s) = unsafe {
        (
            core::slice::from_raw_parts_mut(h, hn),
            core::slice::from_raw_parts_mut(t, tn),
            core::slice::from_raw_parts(s, hn + tn),
        )
    };
    tinyslice::copy_to_split(h, t, s)
}

/// Both slices cut to the same run-time length: no length check remains.
#[no_mangle]
pub unsafe extern "C" fn same_len_any(d: *mut u16, s: *const u16, n: usize) {
    let (d, s) = unsafe {
        (
            core::slice::from_raw_parts_mut(d, n),
            core::slice::from_raw_parts(s, n),
        )
    };
    tinyslice::copy_from_slice(d, s);
    let raw =
        unsafe { core::slice::from_raw_parts_mut(d.as_mut_ptr().cast::<MaybeUninit<u16>>(), n) };
    tinyslice::copy_uninit(raw, s);
    tinyslice::fill(d, 7);
}

#[no_mangle]
pub unsafe extern "C" fn eq_u8_rt(a: *const u8, b: *const u8, n: usize) -> bool {
    n.wrapping_sub(1) < 3
        && tinyslice::eq(unsafe { core::slice::from_raw_parts(a, n) }, unsafe {
            core::slice::from_raw_parts(b, n)
        })
}

#[no_mangle]
pub extern "C" fn eq_u8_3(a: &[u8; 3], b: &[u8; 3]) -> bool {
    tinyslice::eq(a, b)
}

#[no_mangle]
pub unsafe extern "C" fn contains_any(h: *const u8, n: usize, b: u8) -> bool {
    tinyslice::contains(unsafe { core::slice::from_raw_parts(h, n) }, b)
}

probe::keep!(
    copy_u8_1,
    copy_u8_2,
    copy_u8_3,
    copy_u8_rt,
    copy_u8_rt0,
    copy_u8_any,
    fill_u8_1,
    fill_u8_2,
    fill_u8_3,
    fill_u8_rt,
    cfs_u8_3,
    uninit_u8_3,
    copy_u16_1,
    copy_u16_2,
    copy_u16_3,
    copy_u16_rt,
    copy_u16_rt0,
    copy_u16_any,
    fill_u16_1,
    fill_u16_2,
    fill_u16_3,
    fill_u16_rt,
    cfs_u16_3,
    uninit_u16_3,
    copy_u32_1,
    copy_u32_2,
    copy_u32_3,
    copy_u32_rt,
    copy_u32_rt0,
    copy_u32_any,
    fill_u32_1,
    fill_u32_2,
    fill_u32_3,
    fill_u32_rt,
    cfs_u32_3,
    uninit_u32_3,
    same_len_any,
    eq_u8_rt,
    eq_u8_3,
    contains_any,
    cap_u8_2_rt,
    cap_u8_2_k1,
    cap_u8_2_k2,
    cap_u8_2_k3,
    cap_u8_3_rt,
    cap_u8_3_k1,
    cap_u8_3_k3,
    cap_u8_3_k5,
    cap_u8_4_rt,
    cap_u8_4_k2,
    cap_u8_4_k3,
    cap_u8_4_k4,
    cap_u8_4_k5,
    cap_u16_2_rt,
    cap_u16_2_k1,
    cap_u16_2_k3,
    cap_u16_3_rt,
    cap_u16_3_k2,
    cap_u16_3_k3,
    cap_u16_3_k4,
    cap_u16_4_rt,
    cap_u16_4_k3,
    cap_u16_4_k4,
    cap_u16_4_k6,
    cap_u32_2_rt,
    cap_u32_2_k2,
    cap_u32_2_k4,
    cap_u32_3_rt,
    cap_u32_3_k1,
    cap_u32_3_k3,
    cap_u32_4_rt,
    cap_u32_4_k2,
    cap_u32_4_k4,
    cap_u32_4_k5,
    cap_safe_u8_4,
    all_eq_u8,
    all_eq_i16,
    all_eq_u32,
    split_from_same,
    split_to_same,
    split_cap_u8_4,
    split_cap_u8_2,
    split_cap_u16_3,
    split_cap_u32_4,
    split_cap_word,
    le_write_rt,
    le_write_4,
    le_read_rt,
    le_read_4,
    le_put_rt,
    le_get_rt,
    ring_4_const,
    ring_2_const,
    ring_4_rt,
);
