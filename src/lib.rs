#![doc = include_str!("../README.md")]
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};

/// Copies `n` elements from `src` to `dst`.
///
/// Counts of 0 to 3 are copied at the call site, as
/// [`copy_nonoverlapping_at_most::<T, 3>`](copy_nonoverlapping_at_most) does
/// it, each element with one load and one store of its own width. A count of
/// 0 copies nothing and makes no call. Any other count goes to
/// [`core::ptr::copy_nonoverlapping`], which the compiler turns into a call
/// to `memcpy` unless the size is a small constant.
///
/// # Safety
///
/// The caller must uphold the contract of [`core::ptr::copy_nonoverlapping`]:
/// `src` is valid for reads of `n` elements, `dst` is valid for writes of `n`
/// elements, both are aligned for `T`, and the two regions do not overlap.
#[inline(always)]
pub unsafe fn copy_nonoverlapping<T: Copy>(src: *const T, dst: *mut T, n: usize) {
    unsafe {
        if n <= 3 {
            copy_nonoverlapping_at_most::<T, 3>(src, dst, n)
        } else {
            core::ptr::copy_nonoverlapping(src, dst, n)
        }
    }
}

struct Cap<const MAX: usize>;

impl<const MAX: usize> Cap<MAX> {
    const OK: () = assert!(MAX <= 4, "tinyslice: the cap is at most 4 elements");
}

/// Copies the first `min(n, MAX)` elements from `src` to `dst`, with no loop
/// and no call.
///
/// Each element is copied with one load and one store of its own width, in
/// address order. A count above `MAX` copies `MAX` elements. `MAX` is at most
/// 4, and a larger one fails to compile:
///
/// ```compile_fail
/// let (src, mut dst) = ([0u8; 5], [0u8; 5]);
/// unsafe { tinyslice::copy_nonoverlapping_at_most::<u8, 5>(src.as_ptr(), dst.as_mut_ptr(), 5) };
/// ```
///
/// # Safety
///
/// `src` is valid for reads and `dst` for writes of `min(n, MAX)` elements,
/// both are aligned for `T`, and the two regions do not overlap.
#[inline(always)]
pub unsafe fn copy_nonoverlapping_at_most<T: Copy, const MAX: usize>(
    src: *const T,
    dst: *mut T,
    n: usize,
) {
    let () = Cap::<MAX>::OK;
    // The chain is written out because a loop with the constant bound `MAX`
    // stays a loop.
    unsafe {
        if MAX == 0 || n == 0 {
            return;
        }
        write_volatile(dst, read_volatile(src));
        if MAX == 1 || n == 1 {
            return;
        }
        write_volatile(dst.add(1), read_volatile(src.add(1)));
        if MAX == 2 || n == 2 {
            return;
        }
        write_volatile(dst.add(2), read_volatile(src.add(2)));
        if MAX == 3 || n == 3 {
            return;
        }
        write_volatile(dst.add(3), read_volatile(src.add(3)));
    }
}

/// Copies the first `min(dst.len(), src.len(), MAX)` elements of `src` into
/// `dst` and returns that count.
///
/// The copy is the one of [`copy_nonoverlapping_at_most`]. It never panics.
/// The elements of `dst` past the count keep their values.
#[inline(always)]
pub fn copy_at_most<T: Copy, const MAX: usize>(dst: &mut [T], src: &[T]) -> usize {
    let n = if dst.len() < src.len() {
        dst.len()
    } else {
        src.len()
    };
    // SAFETY: `n` is inside both slices, and a `&mut` slice never overlaps a
    // `&` slice.
    unsafe { copy_nonoverlapping_at_most::<T, MAX>(src.as_ptr(), dst.as_mut_ptr(), n) };
    if n < MAX {
        n
    } else {
        MAX
    }
}

/// Copies `head` and then `tail` into `dst`, up to `MAX` elements and up to
/// the end of `dst`, and returns the count.
///
/// The count is `min(dst.len(), head.len() + tail.len(), MAX)`. Each part is
/// copied as in [`copy_nonoverlapping_at_most`], with no loop and no call. It
/// never panics. The elements of `dst` past the count keep their values.
/// `MAX` is at most 4.
#[inline(always)]
pub fn copy_from_split_at_most<T: Copy, const MAX: usize>(
    dst: &mut [T],
    head: &[T],
    tail: &[T],
) -> usize {
    let d = if dst.len() < MAX { dst.len() } else { MAX };
    let h = if head.len() < d { head.len() } else { d };
    let t = if tail.len() < d - h {
        tail.len()
    } else {
        d - h
    };
    let p = dst.as_mut_ptr();
    // SAFETY: `h + t <= dst.len()`, each count is inside its part, and a
    // `&mut` slice never overlaps a `&` slice.
    unsafe {
        copy_nonoverlapping_at_most::<T, MAX>(head.as_ptr(), p, h);
        copy_nonoverlapping_at_most::<T, MAX>(tail.as_ptr(), p.add(h), t);
    }
    h + t
}

/// Copies all elements of `src` into `dst`.
///
/// It behaves like [`<[T]>::copy_from_slice`](slice::copy_from_slice), and
/// counts of 1 to 3 are copied as in [`copy_nonoverlapping`].
///
/// # Panics
///
/// Panics when the two slices have different lengths. The panic message is
/// a constant string and not the one of the standard method, so the
/// mismatch path does not link the formatting code of `core`.
#[inline(always)]
pub fn copy_from_slice<T: Copy>(dst: &mut [T], src: &[T]) {
    if dst.len() != src.len() {
        len_mismatch();
    }
    // SAFETY: both slices hold `src.len()` elements, and a `&mut` slice
    // never overlaps a `&` slice.
    unsafe { copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), src.len()) };
}

/// Copies all elements of `src` into uninitialized storage and returns
/// `dst` as the initialized slice.
///
/// It behaves like [`copy_from_slice`] for `MaybeUninit` elements.
///
/// # Panics
///
/// Panics when the two slices have different lengths, with the same
/// constant message as [`copy_from_slice`].
#[inline(always)]
pub fn copy_uninit<'a, T: Copy>(dst: &'a mut [MaybeUninit<T>], src: &[T]) -> &'a mut [T] {
    if dst.len() != src.len() {
        len_mismatch();
    }
    let p = dst.as_mut_ptr().cast::<T>();
    // SAFETY: as in `copy_from_slice`. `MaybeUninit<T>` has the layout of
    // `T`, and every element of `dst` is initialized after the copy.
    unsafe {
        copy_nonoverlapping(src.as_ptr(), p, src.len());
        core::slice::from_raw_parts_mut(p, src.len())
    }
}

/// Copies `head` and then `tail` into `dst`.
///
/// Each part is copied as in [`copy_nonoverlapping`], so a part of 0 to 3
/// elements makes no call and a longer one calls `memcpy`.
///
/// # Panics
///
/// Panics when `head.len() + tail.len()` is not `dst.len()`, with the same
/// constant message as [`copy_from_slice`].
#[inline(always)]
pub fn copy_from_split<T: Copy>(dst: &mut [T], head: &[T], tail: &[T]) {
    if split_mismatch::<T>(dst.len(), head.len(), tail.len()) {
        len_mismatch();
    }
    let d = dst.as_mut_ptr();
    // SAFETY: the two parts tile `dst`, and a `&mut` slice never overlaps a
    // `&` slice.
    unsafe {
        copy_nonoverlapping(head.as_ptr(), d, head.len());
        copy_nonoverlapping(tail.as_ptr(), d.add(head.len()), tail.len());
    }
}

/// Copies the first `head.len()` elements of `src` into `head` and the rest
/// into `tail`.
///
/// Each part is copied as in [`copy_nonoverlapping`].
///
/// # Panics
///
/// Panics when `head.len() + tail.len()` is not `src.len()`, with the same
/// constant message as [`copy_from_slice`].
#[inline(always)]
pub fn copy_to_split<T: Copy>(head: &mut [T], tail: &mut [T], src: &[T]) {
    if split_mismatch::<T>(src.len(), head.len(), tail.len()) {
        len_mismatch();
    }
    let s = src.as_ptr();
    // SAFETY: the two parts tile `src`, and a `&mut` slice never overlaps a
    // `&` slice.
    unsafe {
        copy_nonoverlapping(s, head.as_mut_ptr(), head.len());
        copy_nonoverlapping(s.add(head.len()), tail.as_mut_ptr(), tail.len());
    }
}

// A wrapping sum folds away when the caller cuts the whole to the sum, and
// `checked_sub` does not. Only a zero-sized `T` can have parts whose sum
// overflows, so the overflow test folds away for every other type.
#[inline(always)]
fn split_mismatch<T>(whole: usize, head: usize, tail: usize) -> bool {
    head.wrapping_add(tail) != whole
        || (core::mem::size_of::<T>() == 0 && head.checked_add(tail).is_none())
}

#[cold]
#[inline(never)]
fn len_mismatch() -> ! {
    panic!("tinyslice: source and destination lengths differ")
}

/// Sets every element of `dst` to `value`.
///
/// Slices of 1 to 3 elements are filled at the call site with one store per
/// element. Longer ones are filled by a loop, which the compiler turns into a
/// call to `memset` when `value` is one repeated byte.
#[inline(always)]
pub fn fill<T: Copy>(dst: &mut [T], value: T) {
    let p = dst.as_mut_ptr();
    // SAFETY: every store is below `dst.len()`.
    unsafe {
        match dst.len() {
            0 => {}
            1 => write_volatile(p, value),
            2 => {
                write_volatile(p, value);
                write_volatile(p.add(1), value);
            }
            3 => {
                write_volatile(p, value);
                write_volatile(p.add(1), value);
                write_volatile(p.add(2), value);
            }
            _ => dst.fill(value),
        }
    }
}

/// Returns `true` when `a` and `b` have the same length and the same bytes.
///
/// Slices of 1 to 3 bytes are compared at the call site. Longer ones go to
/// the slice `==`, which becomes a call to `memcmp` or `bcmp`.
#[inline(always)]
pub fn eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let (x, y) = (a.as_ptr(), b.as_ptr());
    // SAFETY: both slices hold `a.len()` bytes and every load is below it.
    unsafe {
        match a.len() {
            0 => true,
            1 => *x == *y,
            2 => *x == *y && *x.add(1) == *y.add(1),
            3 => *x == *y && *x.add(1) == *y.add(1) && *x.add(2) == *y.add(2),
            _ => a == b,
        }
    }
}

/// Returns `true` when every element of `s` equals `v`. An empty slice gives
/// `true`.
///
/// The scan is a plain loop with one load per element and no call.
#[inline]
pub fn all_eq<T: Copy + PartialEq>(s: &[T], v: T) -> bool {
    // An explicit loop with an early return is larger than this form.
    !s.iter().any(|x| *x != v)
}

/// Returns `true` when `haystack` holds `byte`.
///
/// The search is a plain byte loop. `<[u8]>::contains` goes through the
/// word-at-a-time search in `core`, which is larger than this loop.
#[inline]
pub fn contains(haystack: &[u8], byte: u8) -> bool {
    for &b in haystack {
        if b == byte {
            return true;
        }
    }
    false
}

/// Writes the first `min(n, 4)` bytes of `v.to_le_bytes()` at `dst`, with no
/// loop and no call.
///
/// The bytes are stored in address order from the value in a register,
/// shifted down one byte at a time, so `dst` needs no alignment. Where the
/// compiler knows the alignment of `dst` it may join the bytes into wider
/// stores.
///
/// # Safety
///
/// `dst` is valid for writes of `min(n, 4)` bytes.
#[inline(always)]
pub unsafe fn write_le_bytes(dst: *mut u8, v: u32, n: usize) {
    // Plain stores: with the bytes in a register there is no copy for the
    // compiler to turn into `memcpy`, and volatile stores would keep two
    // bytes at an aligned address from joining into one store.
    unsafe {
        if n == 0 {
            return;
        }
        dst.write(v as u8);
        if n == 1 {
            return;
        }
        dst.add(1).write((v >> 8) as u8);
        if n == 2 {
            return;
        }
        dst.add(2).write((v >> 16) as u8);
        if n == 3 {
            return;
        }
        dst.add(3).write((v >> 24) as u8);
    }
}

/// Reads `min(n, 4)` bytes at `src` as the low bytes of a little-endian
/// `u32`, with no loop and no call. The bytes above them are zero.
///
/// For `n` of 4 or more it returns `u32::from_le_bytes` of the first 4
/// bytes. Each byte is one byte load, and `src` needs no alignment.
///
/// # Safety
///
/// `src` is valid for reads of `min(n, 4)` bytes.
#[inline(always)]
pub unsafe fn read_le_bytes(src: *const u8, n: usize) -> u32 {
    unsafe {
        if n == 0 {
            return 0;
        }
        let mut v = src.read() as u32;
        if n == 1 {
            return v;
        }
        v |= (src.add(1).read() as u32) << 8;
        if n == 2 {
            return v;
        }
        v |= (src.add(2).read() as u32) << 16;
        if n == 3 {
            return v;
        }
        v | (src.add(3).read() as u32) << 24
    }
}

/// Copies the first `min(dst.len(), 4)` bytes of `v.to_le_bytes()` into
/// `dst` and returns that count.
///
/// The store is the one of [`write_le_bytes`]. It never panics. The bytes of
/// `dst` past the count keep their values.
#[inline(always)]
pub fn put_le_bytes(dst: &mut [u8], v: u32) -> usize {
    let n = if dst.len() < 4 { dst.len() } else { 4 };
    // SAFETY: `n` is inside `dst`.
    unsafe { write_le_bytes(dst.as_mut_ptr(), v, n) };
    n
}

/// Returns the first `min(src.len(), 4)` bytes of `src` as the low bytes of
/// a little-endian `u32`. The bytes above them are zero.
///
/// The load is the one of [`read_le_bytes`]. It never panics.
#[inline(always)]
pub fn get_le_bytes(src: &[u8]) -> u32 {
    // SAFETY: `read_le_bytes` reads at most `src.len()` bytes.
    unsafe { read_le_bytes(src.as_ptr(), src.len()) }
}

/// Returns the `N` bytes of the ring buffer `ring` from index `at`, wrapping
/// past its end, with no loop and no call.
///
/// Byte `i` is `ring[(at + i) & (ring.len() - 1)]`, so for a length that is
/// a power of two the index wraps as `% ring.len()` would. `N` is at most 4,
/// and a larger one fails to compile:
///
/// ```compile_fail
/// let ring = [0u8; 8];
/// let _: [u8; 5] = tinyslice::ring_array(&ring, 6);
/// ```
///
/// It never panics. A masked index is inside the ring whatever its length,
/// and an empty ring gives zeros. The code is one test for the empty ring and
/// one masked index and one byte load per byte. On a ring of constant length
/// the test folds away.
#[inline(always)]
pub fn ring_array<const N: usize>(ring: &[u8], at: usize) -> [u8; N] {
    let () = Cap::<N>::OK;
    let mut out = [0u8; N];
    if ring.is_empty() {
        return out;
    }
    let mask = ring.len() - 1;
    let p = ring.as_ptr();
    // A checked index leaves one bounds check per byte on a ring of run-time
    // length, since the optimizer does not always see that the masked index
    // is below the length.
    // SAFETY: `(at + i) & mask <= mask < ring.len()`.
    let byte = |i: usize| unsafe { *p.add(at.wrapping_add(i) & mask) };
    // Written out for the same reason as the capped copy.
    if let Some(x) = out.get_mut(0) {
        *x = byte(0);
    }
    if let Some(x) = out.get_mut(1) {
        *x = byte(1);
    }
    if let Some(x) = out.get_mut(2) {
        *x = byte(2);
    }
    if let Some(x) = out.get_mut(3) {
        *x = byte(3);
    }
    out
}

#[cfg(test)]
mod tests;
