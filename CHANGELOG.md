# Changelog

## Unreleased

- `copy_nonoverlapping`, `copy_from_slice`, `copy_uninit`, `fill`, `eq` and `contains`.
- `examples/optional`, a wrapper module for libraries that keep this crate behind an optional feature.
- `copy_nonoverlapping_at_most` and `copy_at_most`, a copy of at most `MAX` elements (`MAX` up to 4) with no loop
  and no call.
- `all_eq`, a check that every element of a slice equals one value.
- `copy_from_split` and `copy_to_split`, a copy between one slice and two parts.
- `copy_from_split_at_most`, a copy of at most `MAX` elements from two parts into one slice, with no loop and no
  call.
- `write_le_bytes`, `read_le_bytes`, `put_le_bytes` and `get_le_bytes`, a store and a load of up to 4 little-endian
  bytes of a `u32` at any address, with no loop and no call.
- `ring_array`, a read of up to 4 bytes of a ring buffer from any index, wrapping past its end, with no loop, no
  call and no panic.
