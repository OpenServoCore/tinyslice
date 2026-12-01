//! A library with an optional `tinyslice` feature. It holds no code of its
//! own beyond tests of `slice.rs`, which run with the feature on and off.
#![no_std]

mod slice;

#[cfg(test)]
mod tests {
    extern crate std;

    use core::mem::MaybeUninit;
    use std::vec::Vec;

    use crate::slice;

    fn values<T: Copy>(n: usize, make: impl Fn(usize) -> T) -> Vec<T> {
        (0..n).map(make).collect()
    }

    fn copies<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
        for n in 0..=8 {
            let src = values(n, make);
            let mut dst = values(n + 2, |i| make(i + 100));
            let before = dst.clone();
            slice::copy_from_slice(&mut dst[..n], &src);
            assert_eq!(&dst[..n], &src[..]);
            assert_eq!(&dst[n..], &before[n..]);

            let mut raw: Vec<MaybeUninit<T>> = (0..n).map(|_| MaybeUninit::uninit()).collect();
            assert_eq!(slice::copy_uninit(&mut raw, &src), &src[..]);

            let mut out = values(n, |i| make(i + 50));
            unsafe { slice::copy_nonoverlapping(src.as_ptr(), out.as_mut_ptr(), n) };
            assert_eq!(out, src);
        }
    }

    #[test]
    fn copy_forms() {
        copies(|i| i as u8);
        copies(|i| i as u16);
        copies(|i| i as u32);
    }

    #[test]
    #[should_panic]
    fn copy_from_slice_length_mismatch() {
        slice::copy_from_slice(&mut [0u8; 3], &[1, 2]);
    }

    #[test]
    #[should_panic]
    fn copy_uninit_length_mismatch() {
        let mut raw = [MaybeUninit::<u16>::uninit(); 2];
        slice::copy_uninit(&mut raw, &[1, 2, 3]);
    }

    fn capped<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
        for dn in 0..=6 {
            for sn in 0..=6 {
                let src = values(sn, make);
                let mut dst = values(dn, |i| make(i + 100));
                let mut want = dst.clone();
                let k = dn.min(sn).min(3);
                want[..k].copy_from_slice(&src[..k]);
                assert_eq!(slice::copy_at_most::<T, 3>(&mut dst, &src), k);
                assert_eq!(dst, want);

                let mut out = values(sn, |i| make(i + 50));
                let mut want = out.clone();
                let k = sn.min(4);
                want[..k].copy_from_slice(&src[..k]);
                unsafe {
                    slice::copy_nonoverlapping_at_most::<T, 4>(src.as_ptr(), out.as_mut_ptr(), sn)
                };
                assert_eq!(out, want);
            }
        }
    }

    #[test]
    fn capped_copy() {
        capped(|i| i as u8);
        capped(|i| i as u32);
    }

    #[test]
    fn split_copy() {
        for hn in 0..=5 {
            for tn in 0..=5 {
                let head = values(hn, |i| i as u16);
                let tail = values(tn, |i| i as u16 + 50);
                let mut dst = values(hn + tn, |_| 0xEEEE);
                slice::copy_from_split(&mut dst, &head, &tail);
                assert_eq!(dst, [&head[..], &tail[..]].concat());
                let (mut h, mut t) = (values(hn, |_| 0), values(tn, |_| 0));
                slice::copy_to_split(&mut h, &mut t, &dst);
                assert_eq!((h, t), (head.clone(), tail.clone()));
            }
        }
    }

    fn split_capped<T: Copy + PartialEq + core::fmt::Debug>(make: fn(usize) -> T) {
        for hn in 0..=5 {
            for tn in 0..=5 {
                for dn in 0..=5 {
                    let head = values(hn, make);
                    let tail = values(tn, |i| make(i + 50));
                    let whole = [&head[..], &tail[..]].concat();
                    let mut dst = values(dn, |i| make(i + 100));
                    let mut want = dst.clone();
                    let k = dn.min(hn + tn).min(4);
                    want[..k].copy_from_slice(&whole[..k]);
                    assert_eq!(
                        slice::copy_from_split_at_most::<T, 4>(&mut dst, &head, &tail),
                        k
                    );
                    assert_eq!(dst, want);
                }
            }
        }
    }

    #[test]
    fn split_capped_copy() {
        split_capped(|i| i as u8);
        split_capped(|i| i as u32);
    }

    #[test]
    #[should_panic]
    fn copy_from_split_length_mismatch() {
        slice::copy_from_split(&mut [0u8; 4], &[1, 2], &[3]);
    }

    #[test]
    #[should_panic]
    fn copy_to_split_length_mismatch() {
        slice::copy_to_split(&mut [0u8; 2], &mut [0u8; 2], &[1, 2, 3]);
    }

    #[test]
    fn le_bytes() {
        let v = 0x0403_0201u32;
        for n in 0..=6 {
            let k = n.min(4);
            let mut buf = [0xEEu8; 8];
            assert_eq!(slice::put_le_bytes(&mut buf[1..1 + n], v), k);
            assert_eq!(&buf[1..1 + k], &v.to_le_bytes()[..k]);
            assert!(buf[1 + k..].iter().all(|&b| b == 0xEE));
            let low = if k == 4 { v } else { v & ((1 << (8 * k)) - 1) };
            assert_eq!(slice::get_le_bytes(&buf[1..1 + n]), low);

            let mut out = [0xEEu8; 8];
            unsafe { slice::write_le_bytes(out.as_mut_ptr().add(3), v, n) };
            assert_eq!(&out[3..3 + k], &v.to_le_bytes()[..k]);
            assert!(out[3 + k..].iter().all(|&b| b == 0xEE));
            assert_eq!(unsafe { slice::read_le_bytes(out.as_ptr().add(3), n) }, low);
        }
    }

    #[test]
    fn ring_array() {
        let ring: Vec<u8> = values(8, |i| i as u8 + 10);
        for at in 0..20 {
            let want: [u8; 4] = core::array::from_fn(|i| ring[(at + i) % 8]);
            assert_eq!(slice::ring_array::<4>(&ring, at), want);
            assert_eq!(slice::ring_array::<2>(&ring, at), [want[0], want[1]]);
        }
        assert_eq!(slice::ring_array::<3>(&[], 5), [0; 3]);
    }

    #[test]
    fn all_eq() {
        for n in 0..=6 {
            let mut s = [0i16; 6];
            assert!(slice::all_eq(&s[..n], 0));
            assert_eq!(slice::all_eq(&s[..n], 1), n == 0);
            for i in 0..n {
                s[i] = 3;
                assert!(!slice::all_eq(&s[..n], 0));
                s[i] = 0;
            }
        }
    }

    #[test]
    fn fill() {
        for n in 0..=8 {
            let mut buf = [0x11u16; 10];
            slice::fill(&mut buf[..n], 0xBEEF);
            assert!(buf[..n].iter().all(|&x| x == 0xBEEF));
            assert!(buf[n..].iter().all(|&x| x == 0x11));
        }
    }

    #[test]
    fn eq_and_contains() {
        let a = [1u8, 2, 3, 4, 5, 6];
        for n in 0..=a.len() {
            assert!(slice::eq(&a[..n], &a[..n]));
            if n > 0 {
                assert!(!slice::eq(&a[..n], &a[..n - 1]));
                let mut b = a;
                b[n - 1] = 0;
                assert!(!slice::eq(&a[..n], &b[..n]));
            }
            assert_eq!(slice::contains(&a[..n], 4), n >= 4);
            assert!(!slice::contains(&a[..n], 9));
        }
    }
}
