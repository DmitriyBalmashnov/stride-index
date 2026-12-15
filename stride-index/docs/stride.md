# Static Indexing & Cursors (`StrideIndex`, `StrideCursor`)

Use [`StrideIndex`] when every dimension's cardinality is known at compile time.

## Traits

- [`StrideIndex`]: maps a structured type to and from a contiguous `0..CARDINALITY` index range (`index`, `from_index`, `try_from_index`, `from_index_clamped`, `to_cursor`, `head_cursor`, `iter`).
- [`StrideCursor`]: a self-contained, `Copy` position handle mirroring your struct or enum shape, providing `head()`, `from_item()`, `index()`, `range()`, `size()`, `set()` / `try_set()` / `set_clamped()`, `item()`, `set_item()` / `try_set_item()` / `set_item_clamped()`, `sweep()`, `sweep_range()`, and `sweep_items()`.
- [`TrailingCursor`](crate::TrailingCursor): implemented for derived non-empty struct cursors, exposing `trailing()` and zero-arg `trailing_range()` for slicing the contiguous (stride-1) last field.
- [`StaticCursor`](crate::StaticCursor): convenience constructors (`static_head()`, `from_static()`, `from_static_index()`) for static cursors (`Spec = ()`).
- [`SweepExt`](crate::SweepExt): iterator extension trait allowing `.sweep()`, `.sweep_range()`, `.sweep_items()`, `.trailing_ranges()`, and `.trailing_slices()` to chain directly across axes.

## Generated Identifiers

`#[derive(StrideIndex)]` emits a companion `<Type>Cursor` into the **same module** with the **same visibility** as the annotated type. Make sure `<Type>Cursor` does not collide with an existing item in that scope.

## Memory Layout & Cache Locality

`stride-index` uses a **row-major** indexing order: the **last field** (in source declaration order — no `#[repr(C)]` required) is the fastest-varying dimension (stride `1`), and the **first field** is the slowest-varying.

For sequential memory access, make your innermost loop iterate over the **last field**:

```rust
use stride_index::{StrideIndex, primitives::BoundedI32};

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct VoxelCoord {
    x: BoundedI32<0, 3>,
    y: BoundedI32<0, 3>,
    z: BoundedI32<0, 3>,
}

let chunk = [1u8; VoxelCoord::CARDINALITY];
let mut sum = 0u64;
for x in 0..4 {
    for y in 0..4 {
        for z in 0..4 {
            let coord = VoxelCoord { x: x.into(), y: y.into(), z: z.into() };
            sum += chunk[coord.index()] as u64; // sequential, cache-friendly
        }
    }
}
assert_eq!(sum, 64);
```

When sweeping the whole space, [`StrideIndex::iter`] yields every value in cache order (`0..N`) without manual nested loops.

## Axis Sweeps & `trailing_range` Slicing

To walk interior slices without manual `mut cursor` or `set` loops, chain [`StrideCursor::sweep`] / [`StrideCursor::sweep_range`] (via [`SweepExt`](crate::SweepExt)) over outer axes and slice the contiguous trailing dimension directly with [`SweepExt::trailing_slices`](crate::SweepExt::trailing_slices):

```rust
use stride_index::{CursorOf, StaticCursor, StrideCursor, StrideIndex, SweepExt, primitives::BoundedI32};

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct VoxelCoord {
    x: BoundedI32<0, 3>,
    y: BoundedI32<0, 3>,
    z: BoundedI32<0, 3>,
}

let chunk = [1u8; VoxelCoord::CARDINALITY];
let cursor = CursorOf::<VoxelCoord>::static_head().unwrap();

let sum: u64 = cursor
    .sweep_range(|c| &mut c.x, 1..3)
    .sweep(|c| &mut c.y)
    .trailing_slices(&chunk)
    .flatten()
    .map(|&voxel| voxel as u64)
    .sum();

assert_eq!(sum, 32); // 2 * 4 * 4
```
