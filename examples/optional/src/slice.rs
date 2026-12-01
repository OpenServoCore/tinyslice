//! Short-slice helpers. With the `tinyslice` feature on they are the ones
//! from the `tinyslice` crate. With it off they are the standard methods.
//! Both behave the same, panics included.
#![allow(dead_code, unused_imports)]

#[cfg(feature = "tinyslice")]
pub(crate) use tinyslice::{contains, copy_from_slice, copy_nonoverlapping, copy_uninit, eq, fill};

#[cfg(not(feature = "tinyslice"))]
pub(crate) use standard::{contains, copy_from_slice, copy_nonoverlapping, copy_uninit, eq, fill};

#[cfg(not(feature = "tinyslice"))]
mod standard {
    use core::mem::MaybeUninit;

    pub(crate) use core::ptr::copy_nonoverlapping;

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
    pub(crate) fn contains(haystack: &[u8], byte: u8) -> bool {
        haystack.contains(&byte)
    }
}
