# Limitations & Future Work

This document tracks known architectural asymmetries and planned design improvements.

---

## 1. Flat Cursors (`FlatCursor<T>`) vs. Tree Cursors (`<T as DynStrideIndex>::Cursor`)

### Current Behavior
- **`StaticStrategy` (structs) — Flat Cursor**: every field of `FooCursor` has type `FlatCursor<FieldTy>`, collapsing each nested subtree into a single-word `#[repr(transparent)]` `usize`.
- **`DynamicStrategy` (structs) — Tree Cursor**: every field of `FooCursor` has type `<FieldTy as DynStrideIndex>::Cursor`, preserving the full nested structure.
- **Both strategies (enums)**: `StaticStrategy` uses `FlatCursor<FieldTy>` for variant payload fields; `DynamicStrategy` uses `<FieldTy as DynStrideIndex>::Cursor`.

### Limitation
Because `StaticStrategy` emits a **flat cursor** for structs, nested static structs cannot drill down into grandchild fields through the outer cursor:

```rust,ignore
// Given `StateAction<State, Action>` where `State { x, y, facing, hp }`:
let cursor: StateActionCursor<State, Action> = CursorOf::<StateAction<State, Action>>::from_static(&key);

cursor.action.range(); // ✅ FlatCursor<Action>
cursor.state.x;        // ❌ `cursor.state` is `FlatCursor<State>`, not `StateCursor`
```

By contrast, on a derived `DynStrideIndex` struct `DynOuter { inner: DynInner }`, `cursor.inner` has type `DynInnerCursor` (tree cursor), so `cursor.inner.x` *does* work.

### Trade-Off

| Aspect                               | Flat Cursor (`FlatCursor<FieldTy>`)                                                           | Tree Cursor (`<FieldTy as DynStrideIndex>::Cursor`)                                |
| ------------------------------------ | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Size of `OuterCursor`                | 1 `usize` per direct field (collapses nested subtrees)                                        | Sum of leaf cursors across the entire tree                                         |
| `OuterCursor::index()`               | Single Horner fold over direct fields                                                         | Recursive Horner folds down the tree                                               |
| Deep field access (`cursor.state.x`) | Not available (work on `cursor.state` as a `FlatCursor<State>` or use `StateCursor` directly) | Supported directly                                                                 |
| Generic `Cursor` bounds              | `FlatCursor<S>` itself is projection-free (no `S: StrideIndex` bound on `FlatCursor`), though `StaticStrategy` currently still emits `where S: StrideIndex` on `FooCursor<S>` | Requires `S: DynStrideIndex` bound on `FooCursor<S>` (for `<S as DynStrideIndex>::Cursor` projections) |

**Future work**: Consider making flat vs. tree opt-in via a derive attribute (e.g. `#[stride(tree)]` / `#[stride(flat)]`) if deep static drilling becomes a common need.

---

## 2. `rust-analyzer` & Negative Const-Generic Arguments

`rust-analyzer` currently lowers negative const-generic literals re-emitted inside proc-macro output (such as `BoundedI32<-1, 1>`) to `0` (`BoundedI32<0, 1>`), causing false-positive `E0308` diagnostics even though `rustc` compiles cleanly.

- **`StaticStrategy`**: mitigated by bridging `from_item` / `item` through `usize` (`FlatCursor::new_clamped(StrideIndex::index(..))` and `StrideIndex::from_index(..get())`) so `rust-analyzer` never unifies the field's source type against the macro-re-emitted type.
- **`DynamicStrategy`**: cannot use the same `usize` bridge without adding encode/decode roundtrips on nested tree cursors and breaking zero-cardinality `from_item`. Users hitting this in `#[derive(DynStrideIndex)]` can alias the field type (e.g. `type Delta = BoundedI32<-1, 1>;`) so the derive re-emits the alias identifier rather than the negative literal.

---

## 3. Remaining Polish Items

- **`serde` deserialization bounds on primitives**: `BoundedI32` and `BoundedUsize` currently use `#[serde(transparent)]`, so deserializing an out-of-range value skips bounds validation. Custom `Deserialize` impls (validating or clamping) would close this gap.
- **Signed out-of-range error reporting**: `BoundedI32::try_new(val)` and `DynBoundedI32::try_new(val, spec)` reuse `IndexOutOfBoundsError { index, cardinality }`; when `val < MIN`, `index` saturates to `0`, which produces `"Index 0 is out of bounds"`. A dedicated signed value error type would make this unambiguous.
- **Generic dynamic enums with named variants**: Named-variant sub-spec structs (`{Enum}{Variant}Spec`) do not currently propagate generic parameters from the parent enum.
