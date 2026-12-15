# Stage 2b: Enum Code Generation (`src/enum_gen.rs`)

`enum_gen::impl_enum` rejects empty enums, then iterates over each variant in declaration order, accumulating match arms, variant definitions, and cardinality terms into `EnumDeriveCollector` (`codegen.rs`).

---

## Execution Stages

1. **Validate & Generics**: Reject empty enums; build `GenericsContext` via `strategy.generics_context(generics)`.
2. **Variant Loop**: For each variant:
   - Unit variant → `strategy.push_unit_variant(&mut col, name, &cursor_name, var_ident, &container, &gen_ctx)`
   - Named / tuple variant → `strategy.push_composite_variant(&mut col, vis, name, &cursor_name, var_ident, &container, &gen_ctx)`
   - Each variant computes its base offset via `col.current_offset()` (checked sum of `col.previous_cards`), appends its local cardinality to `col.cardinality_terms` and `col.previous_cards`, and appends a `if state < card { ... return Variant; } state -= card;` branch to `col.from_index_branches`.
3. **Total Cardinality**: Checked sum of all `col.cardinality_terms`.
4. **Emit `Spec` (Dynamic Only)**: `strategy.spec_block` emits:
   - Per-named-variant sub-spec structs: `struct {Enum}{Variant}Spec { pub field: <T as DynStrideIndex>::Spec, ... }`
   - Top-level enum spec struct: `struct {Enum}Spec { pub <variant>_spec: ..., ... }` (unit variants have cardinality `1` and need no spec field; single-field tuple variants flatten directly to `<T as DynStrideIndex>::Spec`; multi-field tuple variants use a tuple of specs).
   - When the `serde` feature is enabled, both `{Enum}{Variant}Spec` and `{Enum}Spec` derive `Serialize`/`Deserialize` via `stride_index::__serde`.
5. **Emit `Cursor` + Boilerplate**: Emits `pub enum {Enum}Cursor` plus manual `Copy`, `Clone`, `Debug`, and `PartialEq` via `emit_cursor_boilerplate`.
6. **Emit `StrideCursor`**: `strategy.cursor_stride_impl`.
7. **Emit `StrideIndex` / `DynStrideIndex`**: `strategy.trait_impl`.

---

## How `Cursor` Differs Between Static and Dynamic Enums

### Static Enums (`StaticStrategy`)
- `pub enum ActionCursor` mirrors `Action` 1:1 with `FlatCursor<FieldTy>` fields and **no hidden fields**.
- `index(&self)` matches the variant and adds the compile-time offset + `generate_static_cursor_horner_fold`.
- `range(&self)` returns `0..#total_cardinality`.
- `set(&mut self, val)`:
  ```rust,ignore
  *self = Self::from_index(val, ());
  ```

### Dynamic Enums (`DynamicStrategy`)
Unlike dynamic structs (where every field is fixed and carries its own cardinality), a dynamic enum's `set(val)` can **transition from Variant A to Variant B**. To know Variant B's field specs and total offset/cardinality, every variant of `{Enum}Cursor` embeds three hidden metadata fields:

- `__offset: usize` — this variant's starting offset in `0..total` (O(1) `index()`)
- `__total: usize` — cached total enum cardinality (O(1) `range()` / `size()`)
- `__spec: {Enum}Spec` — full enum spec (enables cross-variant `set()`)

*(Because Rust sizes an enum to its largest variant, embedding `__spec` in each variant does not multiply its memory footprint by the number of variants.)*

Layout for:
```rust,ignore
#[derive(DynStrideIndex)]
pub enum DynAction {
    Idle,
    Walk(DynBoundedI32),
    Teleport { x: DynBoundedI32, y: DynBoundedI32 },
}
```
Generates:
```rust,ignore
pub enum DynActionCursor {
    Idle {
        __offset: usize,
        __total: usize,
        __spec: DynActionSpec,
    },
    Walk(
        <DynBoundedI32 as DynStrideIndex>::Cursor,
        usize,           // __offset
        usize,           // __total
        DynActionSpec, // __spec
    ),
    Teleport {
        x: <DynBoundedI32 as DynStrideIndex>::Cursor,
        y: <DynBoundedI32 as DynStrideIndex>::Cursor,
        __offset: usize,
        __total: usize,
        __spec: DynActionSpec,
    },
}
```

`StrideCursor` implementation:
- `index(&self)`: matches variant, returns `*__offset` (unit) or `*__offset + mixed_radix_horner(fields)` (composite).
- `range(&self)`: matches variant, returns `0..*__total`.
- `set(&mut self, val)`: mirrors `StaticStrategy` exactly by extracting `spec` via `cursor_spec_arms`:
  ```rust,ignore
  let spec = self.spec();
  *self = Self::from_index(val, spec);
  ```

---

## Invariants & Gotchas for Future Changes

- **`Spec: Copy + Debug + PartialEq + Eq + Hash + Send + Sync + 'static`**: Required on `DynStrideIndex::Spec` because `{Enum}Cursor` embeds `{Enum}Spec` by value (`StrideCursor` requires `Copy + Send + Sync + 'static`) and derived `*Spec` structs implement `Debug + PartialEq + Eq + Hash`.
- **`Debug` and `PartialEq` skip hidden fields**: `emit_variant_debug_arm` and `emit_variant_eq_arm` in `codegen.rs` ignore `__offset`, `__total`, and `__spec` so cursors print and compare cleanly by variant and field values. If you add or reorder hidden fields in dynamic tuple variants, update those two helpers alongside `from_cursor_arms`, `cursor_index_arms`, `cursor_range_arms`, and `cursor_spec_arms`.
- **Generic dynamic enums**: Named-variant sub-spec structs (`{Enum}{Variant}Spec`) and `#[derive(...)]` on `{Enum}Spec` in `DynamicStrategy::spec_block` do not currently thread generic parameters / manual impls the way `StructStrategy::spec_block` does. If generic dynamic enums are needed later, switch `EnumStrategy::spec_block` and `sub_spec_struct_defs` to propagate `GenericsContext` and manual trait impls.
