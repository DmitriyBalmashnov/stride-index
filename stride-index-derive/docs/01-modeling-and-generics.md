# Stage 1: Modeling & Generics (`src/model.rs`)

Before any tokens for `Spec`, `Cursor`, or trait impls are emitted, `model.rs` normalizes `syn` AST structures so downstream codegen handles named structs/variants, tuple structs/variants, and unit structs/variants uniformly.

---

## 1. Crate Path Resolution & `serde` Helpers (`stride_index_crate`, `serde_spec_attrs`)

`stride_index_crate()` uses `proc_macro_crate::crate_name("stride-index")`:
- Inside `stride-index` itself (`FoundCrate::Itself`) → `::stride_index` (resolved via `extern crate self as stride_index;` in `stride-index/src/lib.rs`)
- When renamed in `Cargo.toml` → `::renamed_crate`
- Fallback → `::stride_index`

All generated trait paths (`#krate::StrideIndex`, `#krate::DynStrideIndex`, `#krate::StrideCursor`) go through this helper so derives work regardless of crate renaming or internal tests.

When the `serde` feature is enabled, `serde_spec_attrs` and `stride_index_serde_crate_str` emit `#[derive(Serialize, Deserialize)]` pointed at `stride_index::__serde`, with custom `#[serde(bound(...))]` clauses on `<T as DynStrideIndex>::Spec` for generic specs.

---

## 2. Field Normalization (`ContainerFields` & `FieldBinding`)

`ContainerFields::from_syn(&syn::Fields)` converts `syn::Fields` into:
- `ContainerFields::Named(Vec<FieldBinding>)`
- `ContainerFields::Unnamed(Vec<FieldBinding>)`
- `ContainerFields::Unit`

Each `FieldBinding` stores:
- `index`: positional index (`0, 1, ...`)
- `ident`: `Some(ident)` for named fields, `None` for tuple fields
- `ty`: field type
- `val_id`: hygiene-friendly binding name (`_val_<name>` or `_val_<index>`) used in match patterns and `from_index*` decode locals

Helper methods hide named-vs-tuple syntax differences across `struct_gen`, `enum_gen`, and `strategy`:
- `accessor()` → `field_name` or `0`
- `def_token(vis, ty)` → `pub x: T` or `pub T`
- `init_token(expr)` → `x: expr` or `expr`
- `pattern_token()` → `x: _val_x` or `_val_0`
- `ContainerFields::emit_struct_def`, `wrap_variant_definition`, `wrap_instantiation`, `wrap_destructure`, `self_constructor`

---

## 3. Generics & Where Clauses (`GenericsContext::from_syn`)

`GenericsContext::from_syn(generics, trait_name)` prepares the generic clauses attached to generated `Spec`, `Cursor`, and `impl` blocks:

- For every type parameter `T` on the input type, adds:
  ```rust,ignore
  T: stride_index::StrideIndex        // for StaticStrategy
  T: stride_index::DynStrideIndex     // for DynamicStrategy
  ```
- Because `DynStrideIndex::Spec` itself carries `Copy + Debug + PartialEq + Eq + Hash + Send + Sync + 'static`, no extra per-parameter associated-type bounds are needed in the generated `where` clauses.

### `PhantomData` for Generic Dynamic Structs

When a generic dynamic struct only uses `T` inside associated types (`<T as DynStrideIndex>::Spec` / `<T as DynStrideIndex>::Cursor`), rustc treats `T` as unconstrained on the generated `*Spec` and `*Cursor` structs.

`GenericsContext::phantom_def` appends `_marker: ::core::marker::PhantomData<fn() -> (T1, T2, ...)>` for named structs, or an unnamed `::core::marker::PhantomData<fn() -> (T1, T2, ...)>` field for tuple structs:
```rust,ignore
_marker: ::core::marker::PhantomData<fn() -> (T1, T2, ...)>
```
Using `fn() -> (...)` (instead of `PhantomData<(T1, ...)>`) makes the phantom field unconditionally `Send + Sync + Copy` without inheriting dropck or auto-trait restrictions from `T`.
