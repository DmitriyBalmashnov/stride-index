# Limitations & Future Work

This document tracks known architectural asymmetries and planned design improvements (targeting `0.2.0`+ where breaking changes are involved).

---

## 1. Flat Views (`BoundedView<T>`) vs. Tree Views (`<T as StrideIndex>::View`)

### Current Behavior
- **`StaticStrategy` (structs) — Flat View**: every field of `FooView` has type `BoundedView<FieldTy>`, collapsing each nested subtree into a single-word `#[repr(transparent)]` `usize`.
- **`DynamicStrategy` (structs) — Tree View**: every field of `FooView` has type `<FieldTy as DynStrideIndex>::View`, preserving the full nested structure.
- **Both strategies (enums) — Tree View**: non-unit variant payload fields use `<FieldTy as StrideIndex>::View` / `<FieldTy as DynStrideIndex>::View`.

### Limitation
Because `StaticStrategy` emits a **flat view** for structs, nested static structs cannot drill down into grandchild fields through the outer view:

```rust,ignore
// Given `StateAction<State, Action>` where `State { x, y, facing, hp }`:
let view: StateActionView<State, Action> = key.to_view();

view.action.range(); // ✅ BoundedView<Action>
view.state.x;        // ❌ `view.state` is `BoundedView<State>`, not `StateView`
```

By contrast, on a derived `DynStrideIndex` struct `DynOuter { inner: DynInner }`, `view.inner` has type `DynInnerView` (tree view), so `view.inner.x` *does* work.

### Is Switching Static Structs to Tree Views Possible?
**Yes.** `DynamicStrategy` already emits `<FieldTy as DynStrideIndex>::View` on generic structs (with `GenericsContext` supplying the necessary `where` bounds), and `StaticStrategy` already does the same for enum variant payloads.

Choosing between a **flat view** and a **tree view** is a deliberate size/speed vs. ergonomics trade-off:

| Aspect                             | Flat View (`BoundedView<FieldTy>`)                                                           | Tree View (`<FieldTy as StrideIndex>::View`)                                |
| ---------------------------------- | -------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| Size of `OuterView`                | 1 `usize` per direct field (collapses nested subtrees)                                       | Sum of leaf views across the entire tree                                    |
| `OuterView::index()`               | Single Horner fold over direct fields                                                        | Recursive Horner folds down the tree                                        |
| Deep field access (`view.state.x`) | Not available (must work on `view.state` as a flat `0..State::CARDINALITY` index)            | Supported directly                                                          |
| Generic `View` bounds              | Projection-free (`BoundedView<S>` needs no `S: StrideIndex` on the struct definition itself) | Requires `S: StrideIndex` bound on `FooView<S>` (same as `DynamicStrategy`) |
| Parity with `DynamicStrategy`      | Asymmetric                                                                                   | Symmetric                                                                   |

**Future work**: Decide for `0.2.0` whether to unify on **tree views** everywhere (for deep subview navigation and full static/dynamic parity), unify on **flat views** for top-level struct fields, or make the distinction explicit via an attribute (e.g. `#[stride(tree)]` / `#[stride(flat)]`, or separate `to_view()` vs. `to_tree_view()`).

---

## 2. Self-Contained Dynamic Views (`Spec` inside `DynStrideIndex::View`) & Typed Value Access

### Current Behavior
- **Dynamic enums** already embed `__spec: FooSpec` inside every variant of `FooView` (required so `StrideView::set_unchecked` can switch between variants).
- **Dynamic primitives** do *not* carry their spec: `DynBoundedI32::View` is `DynBoundedUsize` (`{ index: usize, cardinality: usize }`), which discards `DynBoundedI32Spec { min, max }`.
- Consequently:
  1. `DynStrideIndex::from_view_with(view, &spec)` requires passing `&spec` a second time, making it possible to construct a view with `spec_a` and decode it with `spec_b`.
  2. `StrideView` only mutates by `0..CARDINALITY` index (`set(idx)` / `set_unchecked(idx)`). Typed domain helpers like `from_value(&val)`, `set_value(&val)`, and `value() -> T` could be added to static `BoundedView<T>`, but cannot be mirrored cleanly on dynamic views without a `&spec` argument.

### Future Work (`0.2.0`)
Carry `Spec` inside every `DynStrideIndex::View`:
- **`DynBoundedI32`**: storing `{ index: usize, spec: DynBoundedI32Spec }` (`usize + i32 + i32`) is **16 bytes** on 64-bit—the exact same size as `DynBoundedUsize`, with `size()` computed in ~2 integer ops from `min`/`max`.
- **`DynBoundedUsize`**: its `Spec` is already `usize` (cardinality), so `{ index, spec }` is identical to today (16 bytes).
- **Dynamic structs**: each field's view carries its own spec, so `FooView` needs no extra `__spec` field.
- **Trait cleanup**: `DynStrideIndex::from_view(view)` no longer needs `&spec` (eliminating spec-mismatch bugs), and both static and dynamic views can uniformly expose typed value accessors (`from_value`, `set_value`, `value`).

---

## 3. Primitive API Consistency (`0.2.0` Polish)

Small surface-level asymmetries across `stride-index/src/primitives/` to tighten in a future minor/breaking release:

- **`BoundedI32` vs. `DynBoundedI32`**: `BoundedI32` has a private `val` with `.get() -> i32` and `From<i32>`, while `DynBoundedI32(pub i32)` is a public tuple struct without `.get()` or `From<i32>`.
- **Signed out-of-range error reporting**: `BoundedI32::new(val)` and `DynBoundedI32::new(val, spec)` reuse `IndexOutOfBoundsError { index, cardinality }`; when `val < MIN`, `index` is clamped to `0`, which produces a misleading `"Index 0 is out of bounds"` message. A dedicated `ValueOutOfBoundsError` (or signed range error) would make this unambiguous.
- **Inherent constants & methods**: `BoundedI32` exposes inherent `CARDINALITY` and forwarding methods (`index`, `from_index*`, `to_view`, `from_view`), whereas `BoundedUsize` exposes `SIZE` + `index()` and `DynBoundedUsize` exposes `.get()` without inherent `index()`. Standardizing on `CARDINALITY` and consistent inherent/trait methods will reduce surprises.
- **`Deref` asymmetry**: `BoundedView<T>`, `BoundedUsize<N>`, and `DynBoundedUsize` implement `Deref<Target = usize>`, whereas `BoundedI32` does not implement `Deref<Target = i32>`.
- **`serde` deserialization bounds**: `BoundedI32` and `BoundedUsize` currently use `#[serde(transparent)]`, so deserializing an out-of-range value skips bounds validation. Custom `Deserialize` impls (validating or clamping) can tighten this in `0.2.0`.
