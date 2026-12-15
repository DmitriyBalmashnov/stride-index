# Built-In Primitives

Ready-to-use bounded integer, binned floating-point, and flat cursor primitives for composing indexed spaces.

## Static Primitives (`StrideIndex`)

- [`BoundedI32<MIN, MAX>`]: Compile-time inclusive bounded `i32` (`CARDINALITY = MAX - MIN + 1`, `Cursor = FlatCursor<Self>`).
- [`BinnedF32<B, BINS>`] / [`BinnedF64<B, BINS>`] (aliases for [`BinnedFloat`]): Uniformly discretized continuous floats over compile-time [`FloatBounds`]. Define them concisely with [`binned_f32!`](crate::binned_f32) or [`binned_f64!`](crate::binned_f64) *(note: `binned_f32!(Name, ...)` generates both `Name` and `NameBounds` in the current scope)*.
- [`BoundedUsize<CARDINALITY>`]: Zero-cost `#[repr(transparent)]` single-word static index (`Cursor = Self`).

## Dynamic Primitives (`DynStrideIndex`)

- [`DynBoundedI32`] & [`DynBoundedI32Spec`]: Runtime-bounded `i32` over an inclusive `min..=max` range (`Cursor = FlatCursor<Self>`, retaining `DynBoundedI32Spec` so `cursor.item()` decodes directly).
- [`DynBoundedUsize`]: Runtime-bounded index wrapper (`Spec = usize`, `Cursor = Self`).

## Flat Cursors

- [`FlatCursor<T>`](crate::FlatCursor): A self-contained `(index, spec)` [`StrideCursor`](crate::StrideCursor) for any [`DynStrideIndex`](crate::DynStrideIndex) type. For static types (`Spec = ()`), it is a single `usize` with zero runtime overhead; for dynamic types, it holds `T::Spec` so `item()` and `set_item()` work without threading `&spec`.

## Uniform Constructor & Accessor Convention

All built-in primitives follow the same zero-cost Rust surface:
- `new(...) -> Self`: `debug_assert!`s bounds in debug builds; zero-cost in release.
- `try_new(...) -> Result<Self, IndexOutOfBoundsError>`: always-checked fallible constructor.
- `new_clamped(...) -> Self`: clamps out-of-bounds input into the valid range.
- `get(&self) -> T`: `const fn` accessor for the underlying value (primitives intentionally do not implement `Deref`).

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
let decoded = CartPoleState::from_index(flat_idx);
assert_eq!(decoded.index(), flat_idx);
```

## IDE / `rust-analyzer` Note: Negative Const Generics

`rustc` and `cargo` handle negative const-generic bounds such as `BoundedI32<-1, 1>` without issue. However, `rust-analyzer` currently has an upstream limitation where negative const-generic arguments re-emitted inside proc-macro expansions are lowered to `0` (e.g., `FlatCursor<BoundedI32<-1, 1>>` is analyzed as `FlatCursor<BoundedI32<0, 1>>`).

- **`#[derive(StrideIndex)]`:** The derive bridges through `usize` internally so the macro expansion itself does not emit false-positive `E0308` errors in `rust-analyzer`.
- **Remaining IDE false positives:** Calling typed cursor helpers (`cursor.dx.item()`, `cursor.dx.set_item(...)`) on a derived cursor field whose type was written inline with a negative bound, or embedding a negative `BoundedI32` directly inside `#[derive(DynStrideIndex)]`, may still show a false-positive `E0308` (`expected BoundedI32<-1, 1>, found BoundedI32<0, 1>`) in `rust-analyzer`.
- **Mitigation:** Put the negative-bound type behind a type alias (e.g., `type Accel = BoundedI32<-1, 1>;`) and use the alias as the field type. Because the derive macro only re-emits the alias identifier, `rust-analyzer` resolves the negative const generic from user code cleanly.

## Implementing Custom Primitives

Need a custom leaf primitive (e.g., a domain bitfield, non-uniform float bins, or an external newtype)? See [`custom_primitives`] for full manual [`StrideIndex`](crate::StrideIndex) and [`DynStrideIndex`](crate::DynStrideIndex) examples using [`FlatCursor<Self>`](crate::FlatCursor).
