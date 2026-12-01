extern crate std;

use std::vec::Vec;

use core::mem::MaybeUninit;

use crate::{
    all_eq, contains, copy_at_most, copy_from_slice, copy_from_split, copy_from_split_at_most,
    copy_nonoverlapping, copy_nonoverlapping_at_most, copy_to_split, copy_uninit, eq, fill,
    get_le_bytes, put_le_bytes, read_le_bytes, ring_array, write_le_bytes,
};

const MAX_N: usize = if cfg!(miri) { 24 } else { 64 };

fn pattern(n: usize, seed: u8) -> Vec<u8> {
    (0..n)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
        .collect()
}

fn copy_nonoverlapping_sweep<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
    for n in 0..=MAX_N {
        for d in 0..4 {
            for s in 0..4 {
                let src: Vec<T> = (0..n + 8).map(|i| make(i * 7 + 1)).collect();
                let mut dst: Vec<T> = (0..n + 8).map(|i| make(i * 3 + 500)).collect();
                let before = dst.clone();
                unsafe { copy_nonoverlapping(src.as_ptr().add(s), dst.as_mut_ptr().add(d), n) };
                assert_eq!(&dst[d..d + n], &src[s..s + n], "n {n} d {d} s {s}");
                assert_eq!(&dst[..d], &before[..d]);
                assert_eq!(&dst[d + n..], &before[d + n..]);
            }
        }
    }
}

#[test]
fn copy_nonoverlapping_every_count_and_offset() {
    copy_nonoverlapping_sweep(|i| i as u8);
    copy_nonoverlapping_sweep(|i| i as u16);
    copy_nonoverlapping_sweep(|i| i as i16);
    copy_nonoverlapping_sweep(|i| (i as u32).wrapping_mul(0x0101_0101));
    copy_nonoverlapping_sweep(|i| [i as u8, 0, (i >> 3) as u8]);
}

fn copy_sweep<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
    for n in 0..=MAX_N {
        let src: Vec<T> = (0..n).map(|i| make(i + 1)).collect();
        let mut dst: Vec<T> = (0..n + 4).map(|i| make(i + 900)).collect();
        let before = dst.clone();
        copy_from_slice(&mut dst[..n], &src);
        assert_eq!(&dst[..n], &src[..]);
        assert_eq!(&dst[n..], &before[n..]);

        let mut raw: Vec<MaybeUninit<T>> = (0..n).map(|_| MaybeUninit::uninit()).collect();
        let init = copy_uninit(&mut raw, &src);
        assert_eq!(init, &src[..]);
        assert_eq!(init.as_ptr(), raw.as_ptr().cast::<T>());
    }
}

#[test]
fn copy_from_slice_every_length() {
    copy_sweep(|i| i as u8);
    copy_sweep(|i| i as u16);
    copy_sweep(|i| i as u32);
}

#[test]
fn zero_elements_copy_nothing() {
    let src = [7u32; 2];
    let mut dst = [1u32; 2];
    unsafe { copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), 0) };
    copy_from_slice(&mut dst[..0], &src[..0]);
    let mut raw: [MaybeUninit<u32>; 0] = [];
    assert!(copy_uninit(&mut raw, &src[..0]).is_empty());
    assert_eq!(dst, [1, 1]);
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_from_slice_panics_on_a_shorter_source() {
    copy_from_slice(&mut [0u8; 3], &[1, 2]);
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_from_slice_panics_on_a_longer_source() {
    copy_from_slice(&mut [0u16; 1], &[1, 2]);
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_uninit_panics_on_a_length_mismatch() {
    let mut raw = [MaybeUninit::<u32>::uninit(); 4];
    copy_uninit(&mut raw, &[1, 2, 3, 4, 5]);
}

fn fill_sweep<T: Copy + PartialEq + core::fmt::Debug>(values: &[T], other: T) {
    for n in 0..=MAX_N {
        for &v in values {
            let mut buf: Vec<T> = (0..n + 4).map(|_| other).collect();
            fill(&mut buf[..n], v);
            assert!(buf[..n].iter().all(|&x| x == v), "n {n}");
            assert!(buf[n..].iter().all(|&x| x == other));
        }
    }
}

#[test]
fn fill_every_length() {
    fill_sweep(&[0u8, 0x5A, 0xFF], 0x11);
    fill_sweep(&[0u16, 0x1234, 0xFFFF], 0x1111);
    fill_sweep(&[0i16, -2, 300], 7);
    fill_sweep(&[0u32, 0x0102_0304], 9);
}

#[test]
fn eq_matches_slice_eq() {
    for n in 0..=MAX_N {
        let a = pattern(n, 9);
        assert!(eq(&a, &a.clone()));
        if n > 0 {
            assert!(!eq(&a, &a[..n - 1]));
            assert!(!eq(&a[..n - 1], &a));
        }
        for p in 0..n {
            let mut b = a.clone();
            b[p] ^= 0x80;
            assert!(!eq(&a, &b), "n {n} p {p}");
            assert!(!eq(&b, &a), "n {n} p {p}");
        }
    }
}

#[test]
fn contains_matches_slice_contains() {
    for n in 0..=MAX_N {
        let h = pattern(n, 17);
        for byte in [0u8, 17, 48, 0xFF] {
            assert_eq!(contains(&h, byte), h.contains(&byte), "n {n} byte {byte}");
        }
        for &b in &h {
            assert!(contains(&h, b));
        }
    }
}

fn copy_at_most_sweep<T: Copy + PartialEq + core::fmt::Debug, const MAX: usize>(
    make: fn(usize) -> T,
) {
    for n in 0..=MAX + 3 {
        let src: Vec<T> = (0..n + 8).map(|i| make(i * 5 + 3)).collect();
        let mut dst: Vec<T> = (0..n + 8).map(|i| make(i * 3 + 700)).collect();
        let mut want = dst.clone();
        let k = n.min(MAX);
        want[2..2 + k].copy_from_slice(&src[1..1 + k]);
        unsafe {
            copy_nonoverlapping_at_most::<T, MAX>(src.as_ptr().add(1), dst.as_mut_ptr().add(2), n)
        };
        assert_eq!(dst, want, "MAX {MAX} n {n}");
    }
    for dn in 0..=6 {
        for sn in 0..=6 {
            let src: Vec<T> = (0..sn).map(|i| make(i * 7 + 1)).collect();
            let mut dst: Vec<T> = (0..dn).map(|i| make(i + 900)).collect();
            let mut want = dst.clone();
            let k = dn.min(sn).min(MAX);
            want[..k].copy_from_slice(&src[..k]);
            assert_eq!(
                copy_at_most::<T, MAX>(&mut dst, &src),
                k,
                "MAX {MAX} dn {dn} sn {sn}"
            );
            assert_eq!(dst, want, "MAX {MAX} dn {dn} sn {sn}");
        }
    }
}

fn copy_at_most_every_cap<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
    copy_at_most_sweep::<T, 0>(make);
    copy_at_most_sweep::<T, 1>(make);
    copy_at_most_sweep::<T, 2>(make);
    copy_at_most_sweep::<T, 3>(make);
    copy_at_most_sweep::<T, 4>(make);
}

#[test]
fn copy_at_most_copies_up_to_the_cap() {
    copy_at_most_every_cap(|i| i as u8);
    copy_at_most_every_cap(|i| i as u16);
    copy_at_most_every_cap(|i| (i as u32).wrapping_mul(0x0101_0101));
    copy_at_most_every_cap(|i| [i as u8, 0x5A, (i >> 3) as u8]);
}

fn all_eq_sweep<T: Copy + PartialEq + core::fmt::Debug>(v: T, other: T) {
    for n in 0..=9 {
        let mut s: Vec<T> = (0..n).map(|_| v).collect();
        assert!(all_eq(&s, v), "n {n}");
        assert_eq!(all_eq(&s, other), n == 0, "n {n}");
        for i in 0..n {
            s[i] = other;
            assert_eq!(all_eq(&s, v), s.iter().all(|x| *x == v), "n {n} i {i}");
            assert!(!all_eq(&s, v), "n {n} i {i}");
            s[i] = v;
        }
    }
}

#[test]
fn all_eq_matches_iter_all() {
    all_eq_sweep(0xFFu8, 0xFE);
    all_eq_sweep(0i16, -1);
    all_eq_sweep(0x8000_0001u32, 1);
}

#[test]
fn split_copies_match_the_concatenation() {
    fn sweep<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
        for hn in 0..=6 {
            for tn in 0..=6 {
                let head: Vec<T> = (0..hn).map(|i| make(i + 1)).collect();
                let tail: Vec<T> = (0..tn).map(|i| make(i + 50)).collect();
                let whole = [&head[..], &tail[..]].concat();
                let mut dst: Vec<T> = (0..hn + tn + 2).map(|i| make(i + 200)).collect();
                let before = dst.clone();
                copy_from_split(&mut dst[1..1 + hn + tn], &head, &tail);
                assert_eq!(&dst[1..1 + hn + tn], &whole[..], "hn {hn} tn {tn}");
                assert_eq!((dst[0], dst[hn + tn + 1]), (before[0], before[hn + tn + 1]));

                let mut h: Vec<T> = (0..hn).map(|i| make(i + 300)).collect();
                let mut t: Vec<T> = (0..tn).map(|i| make(i + 400)).collect();
                copy_to_split(&mut h, &mut t, &whole);
                assert_eq!((h, t), (head, tail), "hn {hn} tn {tn}");
            }
        }
    }
    sweep(|i| i as u8);
    sweep(|i| (i as u16).wrapping_mul(0x0101));
}

fn split_at_most_sweep<T: Copy + PartialEq + core::fmt::Debug, const MAX: usize>(
    make: fn(usize) -> T,
) {
    for hn in 0..=6 {
        for tn in 0..=6 {
            for dn in 0..=6 {
                let head: Vec<T> = (0..hn).map(|i| make(i + 1)).collect();
                let tail: Vec<T> = (0..tn).map(|i| make(i + 50)).collect();
                let whole = [&head[..], &tail[..]].concat();
                let mut buf: Vec<T> = (0..dn + 2).map(|i| make(i + 200)).collect();
                let mut want = buf.clone();
                let k = dn.min(hn + tn).min(MAX);
                want[1..1 + k].copy_from_slice(&whole[..k]);
                let got = copy_from_split_at_most::<T, MAX>(&mut buf[1..1 + dn], &head, &tail);
                assert_eq!(got, k, "MAX {MAX} hn {hn} tn {tn} dn {dn}");
                assert_eq!(buf, want, "MAX {MAX} hn {hn} tn {tn} dn {dn}");
            }
        }
    }
}

#[test]
fn copy_from_split_at_most_copies_the_concatenation_up_to_the_cap() {
    fn every_cap<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
        split_at_most_sweep::<T, 0>(make);
        split_at_most_sweep::<T, 1>(make);
        split_at_most_sweep::<T, 2>(make);
        split_at_most_sweep::<T, 3>(make);
        split_at_most_sweep::<T, 4>(make);
    }
    every_cap(|i| i as u8);
    every_cap(|i| (i as u16).wrapping_mul(0x0101));
    every_cap(|i| (i as u32).wrapping_mul(0x0101_0101));
    every_cap(|i| [i as u8, 0x5A, (i >> 3) as u8]);
}

#[test]
fn copy_from_split_at_most_takes_huge_zero_sized_parts() {
    assert_eq!(
        copy_from_split_at_most::<(), 4>(huge_zst(), huge_zst(), huge_zst()),
        4
    );
    assert_eq!(
        copy_from_split_at_most::<(), 3>(&mut [(); 2], &[], huge_zst()),
        2
    );
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_from_split_panics_when_the_parts_are_short() {
    copy_from_split(&mut [0u8; 4], &[1, 2], &[3]);
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_from_split_panics_when_the_parts_are_long() {
    copy_from_split(&mut [0u16; 2], &[1, 2], &[3]);
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_to_split_panics_when_the_parts_do_not_add_up() {
    copy_to_split(&mut [0u8; 1], &mut [0u8; 1], &[1, 2, 3]);
}

fn huge_zst() -> &'static mut [()] {
    // SAFETY: any length is valid for a zero-sized element.
    unsafe { core::slice::from_raw_parts_mut(core::ptr::NonNull::dangling().as_ptr(), usize::MAX) }
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_from_split_panics_when_a_zero_sized_sum_overflows() {
    copy_from_split(&mut [(); 0], huge_zst(), &[()]);
}

#[test]
#[should_panic(expected = "lengths differ")]
fn copy_to_split_panics_when_a_zero_sized_sum_overflows() {
    copy_to_split(huge_zst(), &mut [(); 1], &[]);
}

#[test]
fn copy_from_split_takes_zero_sized_parts_that_add_up() {
    copy_from_split(huge_zst(), &[(); 0], huge_zst());
}

const LE_VALUES: [u32; 4] = [0, 0x0403_0201, 0xFFFF_FFFF, 0x80C0_E0F0];

#[test]
fn write_le_bytes_stores_the_low_bytes_at_every_offset() {
    for v in LE_VALUES {
        for n in 0..=6 {
            for at in 0..4 {
                let mut buf = pattern(12, 0x33);
                let mut want = buf.clone();
                let k = n.min(4);
                want[at..at + k].copy_from_slice(&v.to_le_bytes()[..k]);
                unsafe { write_le_bytes(buf.as_mut_ptr().add(at), v, n) };
                assert_eq!(buf, want, "v {v:#x} n {n} at {at}");
            }
        }
    }
}

#[test]
fn read_le_bytes_loads_the_low_bytes_at_every_offset() {
    let buf = pattern(12, 0x5D);
    for n in 0..=6 {
        for at in 0..4 {
            let k = n.min(4);
            let mut le = [0u8; 4];
            le[..k].copy_from_slice(&buf[at..at + k]);
            let got = unsafe { read_le_bytes(buf.as_ptr().add(at), n) };
            assert_eq!(got, u32::from_le_bytes(le), "n {n} at {at}");
        }
    }
}

#[test]
fn le_bytes_on_slices_of_every_length() {
    for v in LE_VALUES {
        for n in 0..=6 {
            let mut buf = pattern(n + 2, 0x71);
            let mut want = buf.clone();
            let k = n.min(4);
            want[1..1 + k].copy_from_slice(&v.to_le_bytes()[..k]);
            assert_eq!(put_le_bytes(&mut buf[1..1 + n], v), k, "v {v:#x} n {n}");
            assert_eq!(buf, want, "v {v:#x} n {n}");
            let mask = if k == 4 { !0 } else { (1u32 << (8 * k)) - 1 };
            assert_eq!(get_le_bytes(&buf[1..1 + n]), v & mask, "v {v:#x} n {n}");
        }
    }
}

fn ring_sweep<const N: usize>() {
    for len in [1, 2, 4, 8, 16, 512] {
        let ring = pattern(len, 0x29);
        let ats =
            (0..2 * len.min(16) + 4).chain([len - 1, len, len + 1, usize::MAX - 2, usize::MAX]);
        for at in ats {
            let want: [u8; N] = core::array::from_fn(|i| ring[at.wrapping_add(i) % len]);
            assert_eq!(ring_array::<N>(&ring, at), want, "N {N} len {len} at {at}");
        }
    }
    for len in [3, 5, 6, 7] {
        let ring = pattern(len, 0x47);
        for at in 0..2 * len + 4 {
            let want: [u8; N] = core::array::from_fn(|i| ring[(at + i) & (len - 1)]);
            assert_eq!(ring_array::<N>(&ring, at), want, "N {N} len {len} at {at}");
        }
    }
    for at in [0, 1, usize::MAX] {
        assert_eq!(ring_array::<N>(&[], at), [0; N], "N {N} empty at {at}");
    }
}

#[test]
fn ring_array_wraps_at_every_start() {
    ring_sweep::<0>();
    ring_sweep::<1>();
    ring_sweep::<2>();
    ring_sweep::<3>();
    ring_sweep::<4>();
}
