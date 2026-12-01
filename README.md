# tinyslice

Copy, fill, compare and search for short slices, inlined at the call site.

On a small microcontroller a call to `memcpy` costs more than copying a few bytes. The compiler calls it for a
`copy_from_slice` whenever the length is not a small constant. The functions here copy 1, 2 or 3 elements with
straight loads and stores at the call site and hand longer slices to the usual routines. They are plain Rust and
work on every target. The crate is `no_std`, has no dependencies and builds on stable Rust 1.64 and later.

The routines that serve the longer slices are the program's own choice. The
[`tinymem`](https://github.com/OpenServoCore/tinymem) crate holds small linkable ones for bare-metal targets.

| Function | Stands in for |
| --- | --- |
| `unsafe fn copy_nonoverlapping<T: Copy>(src: *const T, dst: *mut T, n: usize)` | `core::ptr::copy_nonoverlapping` |
| `fn copy_from_slice<T: Copy>(dst: &mut [T], src: &[T])` | `<[T]>::copy_from_slice` |
| `fn copy_uninit<T: Copy>(dst: &mut [MaybeUninit<T>], src: &[T]) -> &mut [T]` | `<[MaybeUninit<T>]>::write_copy_of_slice` |
| `fn fill<T: Copy>(dst: &mut [T], value: T)` | `<[T]>::fill` |
| `fn eq(a: &[u8], b: &[u8]) -> bool` | `a == b` |
| `fn contains(haystack: &[u8], byte: u8) -> bool` | `<[u8]>::contains` |

```rust
let mut reply = [0u16; 3];
tinyslice::copy_from_slice(&mut reply, &[1, 2, 3]);
assert!(tinyslice::contains(&[0x01, 0x05], 0x05));
```

## Behavior

Each function behaves like the standard form it stands in for. `copy_from_slice` and `copy_uninit` panic when the
two lengths differ, as the standard methods do. Their panic message is a constant string, not the standard one, so
the mismatch path links no formatting code. When the compiler can prove the lengths equal, the check and the panic
disappear.

Up to 3 elements, each element is loaded exactly once and stored exactly once, with one access of its own width:
a `u32` element is one word load and one word store. This holds for elements no wider than a machine word, on
every count of 1, 2 or 3, constant or not. Above 3 elements nothing is promised about the accesses: the copy is
whatever `memcpy` the program links, and the fill is a loop the compiler may turn into `memset`.

`eq` uses the same limit and calls `memcmp` or `bcmp` above it. `contains` is a plain loop at every length.
`<[u8]>::contains` goes through a word-at-a-time search in `core` that is about 200 bytes of code.

## Measured on a CH32V006

The inline limit comes from one chip, a WCH CH32V006 (RV32EC with WCH's `Xwchc` extension, 48 MHz, flash with 2
wait states, no instruction cache). Each cell is a byte copy in clock cycles, the same at every pointer
alignment. The call columns include the 12 cycles of the call.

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

## Status

Nothing is published on crates.io yet. The crate can be used as a git dependency.

The CI runs the host tests, Miri, the copy-paste example with its feature on and off, a check of the generated
code on riscv32imc with fat LTO at `opt-level = 3` and `"s"`, and the oldest supported Rust.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at the
user's option.
