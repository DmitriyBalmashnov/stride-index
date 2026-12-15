# Limitations & Future Work

This document tracks known architectural asymmetries and planned design improvements.

---

## 1. Flat Views (`FlatView<T>`) vs. Tree Views (`<T as DynStrideIndex>::View`)

### Current Behavior
- **`StaticStrategy` (structs) — Flat View**: every field of `FooView` has type `FlatView<FieldTy>`, collapsing each nested subtree into a single-word `#[repr(transparent)]` `usize`.
- **`DynamicStrategy` (structs) — Tree View**: every field of `FooView` has type `<FieldTy as DynStrideIndex>::View`, preserving the full nested structure.
- **Both strategies (enums)**: `StaticStrategy` uses `FlatView<FieldTy>` for variant payload fields; `DynamicStrategy` uses `<FieldTy as DynStrideIndex>::View`.

### Limitation
Because `StaticStrategy` emits a **flat view** for structs, nested static structs cannot drill down into grandchild fields through the outer view:

```rust,ignore
// Given `StateAction<State, Action>` where `State { x, y, facing, hp }`:
let view: StateActionView<State, Action> = ViewOf::<StateAction<State, Action>>::from_static(&key);

view.action.range(); // ✅ FlatView<Action>
view.state.x;        // ❌ `view.state` is `FlatView<State>`, not `StateView`
```

By contrast, on a derived `DynStrideIndex` struct `DynOuter { inner: DynInner }`, `view.inner` has type `DynInnerView` (tree view), so `view.inner.x` *does* work.

### Trade-Off

| Aspect                             | Flat View (`FlatView<FieldTy>`)                                                           | Tree View (`<FieldTy as DynStrideIndex>::View`)                                |
| ---------------------------------- | ----------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| Size of `OuterView`                | 1 `usize` per direct field (collapses nested subtrees)                                    | Sum of leaf views across the entire tree                                       |
| `OuterView::index()`               | Single Horner fold over direct fields                                                     | Recursive Horner folds down the tree                                           |
| Deep field access (`view.state.x`) | Not available (work on `view.state` as a `FlatView<State>` or use `StateView` directly)   | Supported directly                                                             |
| Generic `View` bounds              | Projection-free (`FlatView<S>` needs no `S: StrideIndex` on the struct definition itself) | Requires `S: DynStrideIndex` bound on `FooView<S>`                             |

**Future work**: Consider making flat vs. tree opt-in via a derive attribute (e.g. `#[stride(tree)]` / `#[stride(flat)]`) if deep static drilling becomes a common need.

---

## 2. `rust-analyzer` & Negative Const-Generic Arguments

`rust-analyzer` currently lowers negative const-generic literals re-emitted inside proc-macro output (such as `BoundedI32<-1, 1>`) to `0` (`BoundedI32<0, 1>`), causing false-positive `E0308` diagnostics even though `rustc` compiles cleanly.

- **`StaticStrategy`**: mitigated by bridging `from_item` / `item` through `usize` (`FlatView::new_clamped(StrideIndex::index(..))` and `StrideIndex::from_index(..get())`) so `rust-analyzer` never unifies the field's source type against the macro-re-emitted type.
- **`DynamicStrategy`**: cannot use the same `usize` bridge without adding encode/decode roundtrips on nested tree views and breaking zero-cardinality `from_item`. Users hitting this in `#[derive(DynStrideIndex)]` can alias the field type (e.g. `type Delta = BoundedI32<-1, 1>;`) so the derive re-emits the alias identifier rather than the negative literal.

---

## 3. Remaining Polish Items

- **`serde` deserialization bounds on primitives**: `BoundedI32` and `BoundedUsize` currently use `#[serde(transparent)]`, so deserializing an out-of-range value skips bounds validation. Custom `Deserialize` impls (validating or clamping) would close this gap.
- **Signed out-of-range error reporting**: `BoundedI32::try_new(val)` and `DynBoundedI32::try_new(val, spec)` reuse `IndexOutOfBoundsError { index, cardinality }`; when `val < MIN`, `index` saturates to `0`, which produces `"Index 0 is out of bounds"`. A dedicated signed value error type would make this unambiguous.
- **Generic dynamic enums with named variants**: Named-variant sub-spec structs (`{Enum}{Variant}Spec`) do not currently propagate generic parameters from the parent enum.
