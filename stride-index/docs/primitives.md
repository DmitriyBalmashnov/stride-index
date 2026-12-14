# Built-In Primitives

Ready-to-use bounded integer, binned floating-point, and transparent view primitives for composing indexed spaces.

## Static Primitives (`StrideIndex`)

- [`BoundedI32<MIN, MAX>`]: Compile-time inclusive bounded `i32` (`CARDINALITY = MAX - MIN + 1`).
- [`BinnedF32<B, BINS>`] / [`BinnedF64<B, BINS>`] (aliases for [`BinnedFloat`]): Uniformly discretized continuous floats over compile-time [`FloatBounds`]. Define them concisely with [`binned_f32!`](crate::binned_f32) or [`binned_f64!`](crate::binned_f64) *(note: `binned_f32!(Name, ...)` generates both `Name` and `NameBounds` in the current scope)*.
- [`BoundedUsize<CARDINALITY>`] & [`BoundedView<T>`]: Zero-cost `#[repr(transparent)]` single-word static index views.

## Dynamic Primitives (`DynStrideIndex`)

- [`DynBoundedI32`] & [`DynBoundedI32Spec`]: Runtime-bounded `i32` over an inclusive `min..=max` range.
- [`DynBoundedUsize`]: Runtime-bounded index wrapper (`Spec = usize`, also used as the view type for dynamic primitives).

## Discretized Float Example

```rust
use stride_index::{StrideIndex, binned_f64};

// 10 linear bins across [-2.4, 2.4] (cart position)
binned_f64!(CartPos, -2.4, 2.4, 10);
// 12 linear bins across [-0.21, 0.21] rad (~±12° pole angle)
binned_f64!(PoleAngle, -0.21, 0.21, 12);

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
pub struct CartPoleState {
    pub x: CartPos,
    pub theta: PoleAngle,
}

assert_eq!(CartPoleState::CARDINALITY, 120);

let state = CartPoleState {
    x: CartPos::from(1.2),
    theta: PoleAngle::from(-0.05),
};

let flat_idx = state.index();
let decoded = CartPoleState::from_index(flat_idx).unwrap();
assert_eq!(decoded.index(), flat_idx);
```

## Implementing Custom Primitives

Need a custom leaf primitive (e.g., a domain bitfield, non-uniform float bins, or an external newtype)? See [Implementing Custom Primitives](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/custom_primitives.md) for full manual `StrideIndex` and `DynStrideIndex` examples.
