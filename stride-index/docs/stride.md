# Static Indexing & Views (`StrideIndex`, `StrideView`)

Use [`StrideIndex`] when every dimension's cardinality is known at compile time.

## Traits

- [`StrideIndex`]: maps a structured type to and from a contiguous `0..CARDINALITY` index range (`index`, `from_index`, `from_index_unchecked`, `from_index_clamped`, `to_view`, `from_view`).
- [`StrideView`]: a lightweight, `Copy` view mirroring your struct or enum shape, providing `index()`, `range()`, `size()`, `iter()`, `set()`, `set_unchecked()`, and `set_clamped()`.

## Generated Identifiers

`#[derive(StrideIndex)]` emits a companion `<Type>View` into the **same module** with the **same visibility** as the annotated type. Make sure `<Type>View` does not collide with an existing item in that scope.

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

When sweeping the whole space, [`StrideView::iter`] yields indices sequentially (`0..N`) — walking in cache order by default without manual nested loops.

## Subviews & `Range` Slicing

To walk individual dimensions (or narrow a dimension with `Range` ops) without hardcoding bounds or reconstructing the coordinate struct, mutate field subviews in-place using [`StrideView::range`] and [`StrideView::set_unchecked`]:

```rust
use stride_index::{StrideIndex, StrideView, primitives::BoundedI32};

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct VoxelCoord {
    x: BoundedI32<0, 3>,
    y: BoundedI32<0, 3>,
    z: BoundedI32<0, 3>,
}

let chunk = [1u8; VoxelCoord::CARDINALITY];
let mut view = VoxelCoord::from_index(0).unwrap().to_view();
let mut sum = 0u64;

// Narrow x to the interior sub-range (1..3) via DoubleEndedIterator (no underflow risk):
let mut x_inner = view.x.range();
x_inner.next();
x_inner.next_back();

for x in x_inner {
    view.x.set_unchecked(x);
    for y in view.y.range() {
        view.y.set_unchecked(y);
        for z in view.z.range() {
            view.z.set_unchecked(z);
            sum += chunk[view.index()] as u64; // sequential, cache-friendly
        }
    }
}
assert_eq!(sum, 32); // 2 * 4 * 4
```
