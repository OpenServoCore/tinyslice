//! Short-slice helpers. With the `tinyslice` feature on they are the ones
//! from the `tinyslice` crate. With it off they are the standard methods.
//! Both behave the same, panics included.
#![allow(dead_code, unused_imports)]

#[cfg(feature = "tinyslice")]
pub(crate) use tinyslice::{
    all_eq, contains, copy_at_most, copy_from_slice, copy_from_split, copy_from_split_at_most,
    copy_nonoverlapping, copy_nonoverlapping_at_most, copy_to_split, copy_uninit, eq, fill,
    get_le_bytes, put_le_bytes, read_le_bytes, ring_array, write_le_bytes,
};

#[cfg(not(feature = "tinyslice"))]
pub(crate) use standard::{
    all_eq, contains, copy_at_most, copy_from_slice, copy_from_split, copy_from_split_at_most,
    copy_nonoverlapping, copy_nonoverlapping_at_most, copy_to_split, copy_uninit, eq, fill,
    get_le_bytes, put_le_bytes, read_le_bytes, ring_array, write_le_bytes,
};

#[cfg(not(feature = "tinyslice"))]
mod standard {
    use core::mem::MaybeUninit;

    pub(crate) use core::ptr::copy_nonoverlapping;

    struct Cap<const MAX: usize>;

    impl<const MAX: usize> Cap<MAX> {
        const OK: () = assert!(MAX <= 4, "the cap is at most 4 elements");
    }

    #[inline(always)]
    pub(crate) unsafe fn copy_nonoverlapping_at_most<T: Copy, const MAX: usize>(
        src: *const T,
        dst: *mut T,
        n: usize,
    ) {
        let () = Cap::<MAX>::OK;
        // SAFETY: forwarded, for `min(n, MAX)` elements.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, n.min(MAX)) }
    }

    #[inline(always)]
    pub(crate) fn copy_at_most<T: Copy, const MAX: usize>(dst: &mut [T], src: &[T]) -> usize {
        let () = Cap::<MAX>::OK;
        let n = dst.len().min(src.len()).min(MAX);
        dst[..n].copy_from_slice(&src[..n]);
        n
    }

    #[inline(always)]
    pub(crate) fn copy_from_split<T: Copy>(dst: &mut [T], head: &[T], tail: &[T]) {
        let (a, b) = dst.split_at_mut(head.len());
        a.copy_from_slice(head);
        b.copy_from_slice(tail);
    }

    #[inline(always)]
    pub(crate) fn copy_from_split_at_most<T: Copy, const MAX: usize>(
        dst: &mut [T],
        head: &[T],
        tail: &[T],
    ) -> usize {
        let () = Cap::<MAX>::OK;
        let n = dst
            .len()
            .min(MAX)
            .min(head.len().saturating_add(tail.len()));
        let h = n.min(head.len());
        dst[..h].copy_from_slice(&head[..h]);
        dst[h..n].copy_from_slice(&tail[..n - h]);
        n
    }

    #[inline(always)]
    pub(crate) fn copy_to_split<T: Copy>(head: &mut [T], tail: &mut [T], src: &[T]) {
        let (a, b) = src.split_at(head.len());
        head.copy_from_slice(a);
        tail.copy_from_slice(b);
    }

    #[inline(always)]
    pub(crate) fn copy_from_slice<T: Copy>(dst: &mut [T], src: &[T]) {
        dst.copy_from_slice(src)
    }

    #[inline(always)]
    pub(crate) fn copy_uninit<'a, T: Copy>(
        dst: &'a mut [MaybeUninit<T>],
        src: &[T],
    ) -> &'a mut [T] {
        dst.write_copy_of_slice(src)
    }

    #[inline(always)]
    pub(crate) fn fill<T: Copy>(dst: &mut [T], value: T) {
        dst.fill(value)
    }

    #[inline(always)]
    pub(crate) fn eq(a: &[u8], b: &[u8]) -> bool {
        a == b
    }

    #[inline(always)]
    pub(crate) fn all_eq<T: Copy + PartialEq>(s: &[T], v: T) -> bool {
        s.iter().all(|x| *x == v)
    }

    #[inline(always)]
    pub(crate) unsafe fn write_le_bytes(dst: *mut u8, v: u32, n: usize) {
        // SAFETY: forwarded, for `min(n, 4)` bytes.
        unsafe { core::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), dst, n.min(4)) }
    }

    #[inline(always)]
    pub(crate) unsafe fn read_le_bytes(src: *const u8, n: usize) -> u32 {
        let mut b = [0u8; 4];
        // SAFETY: forwarded, for `min(n, 4)` bytes.
        unsafe { core::ptr::copy_nonoverlapping(src, b.as_mut_ptr(), n.min(4)) };
        u32::from_le_bytes(b)
    }

    #[inline(always)]
    pub(crate) fn put_le_bytes(dst: &mut [u8], v: u32) -> usize {
        let n = dst.len().min(4);
        dst[..n].copy_from_slice(&v.to_le_bytes()[..n]);
        n
    }

    #[inline(always)]
    pub(crate) fn get_le_bytes(src: &[u8]) -> u32 {
        let n = src.len().min(4);
        let mut b = [0u8; 4];
        b[..n].copy_from_slice(&src[..n]);
        u32::from_le_bytes(b)
    }

    #[inline(always)]
    pub(crate) fn ring_array<const N: usize>(ring: &[u8], at: usize) -> [u8; N] {
        let () = Cap::<N>::OK;
        let mask = ring.len().wrapping_sub(1);
        core::array::from_fn(|i| ring.get(at.wrapping_add(i) & mask).copied().unwrap_or(0))
    }

    #[inline(always)]
    pub(crate) fn contains(haystack: &[u8], byte: u8) -> bool {
        haystack.contains(&byte)
    }
}
