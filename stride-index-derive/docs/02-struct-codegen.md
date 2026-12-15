# Stage 2a: Struct Code Generation (`src/struct_gen.rs`)

`struct_gen::impl_struct` drives both `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]` through the `StructStrategy` trait.

---

## Execution Stages

1. **Normalize & Generics**: Build `ContainerFields` and `GenericsContext` via `strategy.generics_context(generics)`.
2. **Unit Struct Fast-Path**: If `container.is_unit()`, delegate directly to `strategy.unit_struct_impl` (emits ZST `{}Cursor`—and `{}Spec` for dynamic—with cardinality `1` and index `0`).
3. **Per-Field Mapping**: Call `strategy.map_field(vis, field, i)` for each field to collect:
   - `spec_field_def` (`None` for static, `<T as DynStrideIndex>::Spec` for dynamic)
   - `cursor_field_def` / `cursor_field_ty` (`FlatCursor<T>` for static, `<T as DynStrideIndex>::Cursor` for dynamic; `cursor_field_ty` also supplies `TrailingCursor::Trailing`)
   - `from_item_init` / `item_init` (and `spec_from_cursor_init` for dynamic)
   - `decode_step` (emitted in **reverse** field order for mixed-radix decoding)
   - `read_accessor` / `mut_accessor` / `spec_accessor`
4. **Emit `Spec` (Dynamic Only)**: `strategy.spec_block` emits `struct {}Spec` plus **manual** `Copy`, `Clone`, `Debug`, `PartialEq`, `Eq`, and `Hash` impls (and, when the `serde` feature is enabled, `#[derive(Serialize, Deserialize)]` via `stride_index::__serde`, with custom `<T as DynStrideIndex>::Spec` bounds and `#[serde(skip)]` on `_marker` for generic specs).
   - *Why manual impls instead of `#[derive(...)]`?* On generic structs `Foo<T>`, `#[derive(Copy, Eq, Hash)]` adds bounds on `T` itself rather than `<T as DynStrideIndex>::Spec`. Manual impls only depend on the `where` clause in `GenericsContext`.
   - *Why `Copy + Eq + Hash`?* Dynamic structs can be nested inside dynamic enums, whose `*Spec` derives `Copy`, `Eq`, and `Hash`, and whose `*Cursor` embeds `*Spec` by value.
5. **Emit `Cursor` + Boilerplate**: Emits `struct {}Cursor` with the same named/tuple shape as the source struct, plus manual `Copy`, `Clone`, `Debug`, and `PartialEq` via `emit_cursor_boilerplate`.
6. **Emit `StrideCursor` & `TrailingCursor` (Shared Mixed-Radix)**: Uses `generate_cursor_mixed_radix` (`codegen.rs`) for both static and dynamic structs:
   - `index(&self)`: Horner fold `acc = acc.checked_mul(field.size()) + field.index()`
   - `range(&self)`: `0..product(field.size())`
   - `set(&mut self, val)`: reverse pass over fields doing `field.set(state % size); state /= size;`
   - `TrailingCursor`: exposes the last field's cursor so `cursor.trailing_range()` slices all contiguous indices of the innermost axis in O(1).
7. **Emit `StrideIndex` / `DynStrideIndex`**: `strategy.trait_impl` emits `cardinality` / `CARDINALITY`, `index` / `index_with` (via `generate_horner_fold`), and `from_index` / `from_index_with`.

---

## Static vs. Dynamic Summary

| Aspect | `StaticStrategy` | `DynamicStrategy` |
|---|---|---|
| `Spec` type | None (`()` via blanket impl) | `struct {}Spec` (+ `_marker` if generic) |
| `Cursor` field type | `FlatCursor<FieldTy>` | `<FieldTy as DynStrideIndex>::Cursor` |
| Cardinality | `const CARDINALITY: usize` | `fn cardinality(spec: &Self::Spec) -> usize` |
| `StrideCursor::set` | In-place mixed-radix over fields | In-place mixed-radix over fields (each field cursor carries its own `size()`) |
| `PhantomData` on `Cursor` | Not needed (`FlatCursor<T>` uses `T`) | Added when generic |

---

## Expanded Output Sketch

For:
```rust,ignore
#[derive(DynStrideIndex)]
pub struct DynPos {
    pub x: DynBoundedI32,
    pub y: DynBoundedI32,
}
```
Generated items:
- `pub struct DynPosSpec { pub x: <DynBoundedI32 as DynStrideIndex>::Spec, pub y: ... }` + `Copy`, `Clone`, `Debug`, `PartialEq`, `Eq`, `Hash`
- `pub struct DynPosCursor { pub x: <DynBoundedI32 as DynStrideIndex>::Cursor, pub y: ... }` + `Copy`, `Clone`, `Debug`, `PartialEq`
- `impl StrideCursor for DynPosCursor` (mixed-radix `index`, `range`, `set`, `spec`, `item`)
- `impl TrailingCursor for DynPosCursor` (trailing field `y`)
- `impl DynStrideIndex for DynPos`
