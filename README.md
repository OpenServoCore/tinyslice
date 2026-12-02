# tinyslice

Copy, fill, compare and search for short slices, inlined at the call site.

On a small microcontroller a call to `memcpy` costs more than copying a few bytes. The compiler calls it for a
`copy_from_slice` whenever the length is not a small constant. The functions here copy 1, 2 or 3 elements with
straight loads and stores at the call site and hand longer slices to the usual routines. The capped copy copies at
most a fixed count of up to 4 elements and never calls anything. They are plain Rust and work on every target. The crate is `no_std`, has no dependencies and builds on stable Rust 1.64 and later.

The routines that serve the longer slices are the program's own choice. The
[`tinymem`](https://github.com/OpenServoCore/tinymem) crate holds small linkable ones for bare-metal targets.

## Getting started

The crate is not on crates.io yet, so add it as a git dependency:

```toml
[dependencies]
tinyslice = { git = "https://github.com/OpenServoCore/tinyslice" }
```

Each function is called where the standard form would stand:

```rust
let mut reply = [0u16; 3];
tinyslice::copy_from_slice(&mut reply, &[1, 2, 3]);
let mut word = [0u8; 4];
assert_eq!(tinyslice::copy_at_most::<u8, 4>(&mut word, &[7, 8]), 2);
assert!(tinyslice::all_eq(&word[2..], 0));
assert!(tinyslice::contains(&[0x01, 0x05], 0x05));
```

A library that keeps the crate optional follows [Use from a library](#use-from-a-library).

## Functions

| Function | Stands in for |
| --- | --- |
| `unsafe fn copy_nonoverlapping<T: Copy>(src: *const T, dst: *mut T, n: usize)` | `core::ptr::copy_nonoverlapping` |
| `fn copy_from_slice<T: Copy>(dst: &mut [T], src: &[T])` | `<[T]>::copy_from_slice` |
| `fn copy_uninit<T: Copy>(dst: &mut [MaybeUninit<T>], src: &[T]) -> &mut [T]` | `<[MaybeUninit<T>]>::write_copy_of_slice` |
| `unsafe fn copy_nonoverlapping_at_most<T: Copy, const MAX: usize>(src: *const T, dst: *mut T, n: usize)` | `core::ptr::copy_nonoverlapping(src, dst, n.min(MAX))` |
| `fn copy_at_most<T: Copy, const MAX: usize>(dst: &mut [T], src: &[T]) -> usize` | `<[T]>::copy_from_slice` on the shorter prefix, capped at `MAX` |
| `fn copy_from_split<T: Copy>(dst: &mut [T], head: &[T], tail: &[T])` | `<[T]>::copy_from_slice` on the two parts of `dst.split_at_mut(head.len())` |
| `fn copy_to_split<T: Copy>(head: &mut [T], tail: &mut [T], src: &[T])` | `<[T]>::copy_from_slice` from the two parts of `src.split_at(head.len())` |
| `fn copy_from_split_at_most<T: Copy, const MAX: usize>(dst: &mut [T], head: &[T], tail: &[T]) -> usize` | `copy_at_most` from the two parts in order, capped at `MAX` in all |
| `unsafe fn write_le_bytes(dst: *mut u8, v: u32, n: usize)` | `core::ptr::copy_nonoverlapping` of the first `min(n, 4)` bytes of `v.to_le_bytes()` |
| `unsafe fn read_le_bytes(src: *const u8, n: usize) -> u32` | `u32::from_le_bytes` of `min(n, 4)` bytes, zero above them |
| `fn put_le_bytes(dst: &mut [u8], v: u32) -> usize` | `<[u8]>::copy_from_slice` of `v.to_le_bytes()` on the shorter prefix |
| `fn get_le_bytes(src: &[u8]) -> u32` | `u32::from_le_bytes` of the first `min(src.len(), 4)` bytes, zero above them |
| `fn ring_array<const N: usize>(ring: &[u8], at: usize) -> [u8; N]` | `core::array::from_fn(\|i\| ring[(at + i) % ring.len()])` |
| `fn fill<T: Copy>(dst: &mut [T], value: T)` | `<[T]>::fill` |
| `fn eq(a: &[u8], b: &[u8]) -> bool` | `a == b` |
| `fn all_eq<T: Copy + PartialEq>(s: &[T], v: T) -> bool` | `s.iter().all(\|x\| *x == v)` |
| `fn contains(haystack: &[u8], byte: u8) -> bool` | `<[u8]>::contains` |

## Behavior

Each function behaves like the standard form it stands in for. `copy_from_slice` and `copy_uninit` panic when the
two lengths differ, as the standard methods do. Their panic message is a constant string, not the standard one, so
the mismatch path links no formatting code. When the compiler can prove the lengths equal, the check and the panic
disappear.

Up to 3 elements, each element is loaded exactly once and stored exactly once, with one access of its own width:
a `u32` element is one word load and one word store. This holds for elements no wider than a machine word, on
every count of 0 to 3, constant or not. A count of 0 makes no call. Above 3 elements nothing is promised about the
accesses: the copy is whatever `memcpy` the program links, and the fill is a loop the compiler may turn into
`memset`.

`copy_nonoverlapping_at_most::<T, MAX>` copies the first `min(n, MAX)` elements. A count above `MAX` is not an
error. `MAX` is at most 4, and a larger one fails to compile. The copy is a chain of tests and copies with no loop
and no call, and it gives the same one-access promise for every count. The cost of the volatile accesses behind
that promise is that a constant count does not merge into wider accesses. A constant 2 or 4 bytes is better held
as an integer or an array. `copy_at_most` is the safe form. It copies the first `min(dst.len(), src.len(), MAX)`
elements, returns that count and never panics.

`copy_nonoverlapping` uses the same chain with a cap of 3 for its counts of 0 to 3, so `copy_from_slice` and
`copy_uninit` do too.

`copy_from_split` copies two parts into one slice, and `copy_to_split` copies one slice into two parts. They panic
when the parts do not add up to the whole, with the same constant message as `copy_from_slice`. Each part is
copied as `copy_nonoverlapping` copies it, so a part longer than 3 elements is a call to `memcpy`. The split copy
is meant for code that may call `memcpy`.

`copy_from_split_at_most::<T, MAX>` copies `head` and then `tail` into `dst` and stops at `MAX` elements and at the
end of `dst`. It returns the count, `min(dst.len(), head.len() + tail.len(), MAX)`, and never panics. Each part is
copied by the chain of `copy_nonoverlapping_at_most`, so there is no loop and no call, and the code holds up to
`MAX` copies for each part. It suits a word gathered from the two ends of a ring buffer.

`write_le_bytes` stores the first `min(n, 4)` bytes of `v.to_le_bytes()` at any address, and `read_le_bytes` reads
`min(n, 4)` bytes into the low bytes of a `u32`. `put_le_bytes` and `get_le_bytes` are the safe forms. They take
the count from the slice length, return or use at most 4 bytes and never panic. The byte order is little-endian on
every target, as with `to_le_bytes`. The bytes pass through a register shifted one byte at a time, so the code is a
chain of byte stores or byte loads with no loop and no call, and nothing goes through the stack. The same store
written as `to_le_bytes` and a slice copy of a run-time count becomes a call to `memcpy` or a copy through the
stack. The accesses are plain, not volatile. Where the compiler knows the alignment of the address, it may join the
bytes into one wider access.

`ring_array::<N>` reads `N` bytes of a ring buffer from index `at`, wrapping past the end. Byte `i` is
`ring[(at + i) & (ring.len() - 1)]`, which is the wrap of `% ring.len()` when the length is a power of two. `N` is
at most 4, and a larger one fails to compile. The function never panics. The masked index is inside the ring at
any length, and an empty ring gives zeros. The code is a test for the empty ring and one masked index and one byte
load per byte, with no loop and no call. On a ring of constant length the test folds away, and the code is the
same as an indexed read of each byte.

`eq` uses the same limit as the copy and calls `memcmp` or `bcmp` above it. `all_eq` and `contains` are plain loops
at every length, with one load per element and no call. `<[u8]>::contains` goes through a word-at-a-time search in
`core` that is about 200 bytes of code.

## Measured on a CH32V006

The inline limit comes from one chip, a WCH CH32V006 (RV32EC with WCH's `Xwchc` extension, 48 MHz, flash with 2
wait states, no instruction cache). Each cell is a byte copy in clock cycles, the same at every pointer
alignment. The call columns include the 12 cycles of the call. The inline column was measured on a copy that
branches once on the count to the code for that count. The copy in this crate tests the count after each element
instead, and it has not been measured.

| Bytes | Inline at the call site | Call to a byte loop | Call to an unrolled copy |
| --- | --- | --- | --- |
| 1 | 9 | 27 | 33 |
| 2 | 21 | 39 | 39 |
| 3 | 33 | 51 | 42 |

The inline copy and the faster call are level at 4 bytes. The fill and the compare use the same limit, since a
call costs them as much and their work per element is no larger.

## Use from a library

A library keeps `tinyslice` optional, behind a feature of its own:

```toml
[dependencies]
tinyslice = { git = "https://github.com/OpenServoCore/tinyslice", optional = true }

[features]
tinyslice = ["dep:tinyslice"]
```

The file
[`examples/optional/src/slice.rs`](https://github.com/OpenServoCore/tinyslice/blob/main/examples/optional/src/slice.rs)
is meant to be copied into the library as it stands. It has one function per helper. With the feature on they are
the ones from this crate, with it off the standard methods, so both settings behave the same.

## What it does not offer

Often the smallest copy is no copy:

- Build a large value in place, field by field, instead of building it elsewhere and moving it. A move, a struct
  assignment and an array initializer are each a `memcpy` or `memset` call that no source line names.
- Leave a buffer in `MaybeUninit` until it is written, instead of zeroing it first.
- Compare a constant 2 or 4 bytes as one integer, and lay the data out so that the integer is aligned.
- Read memory-mapped flash in place, as a slice, instead of copying it out.

A hand-written copy or fill loop does not stay a loop. The compiler recognizes it and turns it into a call to
`memcpy` or `memset`, unless something else in the loop body stops it.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at the
user's option.
