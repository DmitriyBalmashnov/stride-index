# `stride-index-derive` Code-Generation Architecture

`stride-index-derive` implements two proc-macro derives—`#[derive(StrideIndex)]` (static, compile-time cardinalities) and `#[derive(DynStrideIndex)]` (dynamic, runtime `Spec`-driven cardinalities)—using a **shared pipeline parameterized by a Strategy trait**.

## Pipeline Stages

```text
DeriveInput (lib.rs)
   │
   ├── Data::Struct ──► struct_gen::impl_struct(strategy, ...)
   ├── Data::Enum   ──► enum_gen::impl_enum(strategy, ...)
   └── Data::Union  ──► compile error
          │
          ▼
Stage 1: Modeling & Generics (model.rs)
   • Normalize named / unnamed / unit fields into ContainerFields & FieldBinding
   • Build GenericsContext (trait bounds on type params & associated Spec types)
          │
          ▼
Stage 2: Strategy Expansion (strategy/{mod,static_impl,dynamic_impl}.rs)
   • StaticStrategy  ─► compile-time CARDINALITY, FlatCursor<T>, no Spec
   • DynamicStrategy ─► runtime Spec structs, <T as DynStrideIndex>::Cursor
          │
          ▼
Stage 3: Math & Trait Helpers (codegen.rs)
   • Horner-fold index & cardinality expressions (checked arithmetic)
   • Mixed-radix StrideCursor index/range/set generation
   • Reverse-order decode steps (static_decode_step / dynamic_decode_step)
   • Manual Copy/Clone/Debug/PartialEq/Eq/Hash boilerplate
          │
          ▼
Stage 4: Token Emission (struct_gen.rs / enum_gen.rs)
   • Spec type (dynamic only; derives Serialize/Deserialize when `serde` is enabled)
   • Cursor type + boilerplate + StrideCursor (+ TrailingCursor for structs) impl
   • StrideIndex or DynStrideIndex impl
```

## Module Map

| File | Role |
|---|---|
| `src/lib.rs` | Macro entry points (`StrideIndex`, `DynStrideIndex`); dispatches to `struct_gen` or `enum_gen` with `StaticStrategy` or `DynamicStrategy`. |
| `src/model.rs` | AST normalization (`ContainerFields`, `FieldBinding`), `GenericsContext`, crate-path resolution (`stride_index_crate`), and `serde` spec-attribute helpers (`serde_spec_attrs`). |
| `src/codegen.rs` | Shared math & boilerplate generators (Horner folds, mixed-radix cursor ops, `EnumDeriveCollector`, manual trait impl helpers). |
| `src/struct_gen.rs` | Orchestrates struct expansion via `StructStrategy`. |
| `src/enum_gen.rs` | Orchestrates enum expansion via `EnumStrategy` and `EnumDeriveCollector`. |
| `src/strategy/mod.rs` | `StructStrategy` and `EnumStrategy` traits plus shared data transfer structs (`FieldMapping`, `StructEmissionData`). |
| `src/strategy/static_impl.rs` | `StaticStrategy` implementation for structs and enums. |
| `src/strategy/dynamic_impl.rs` | `DynamicStrategy` implementation for structs and enums. |

## Stage-by-Stage Guides

1. [01 — Modeling & Generics](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index-derive/docs/01-modeling-and-generics.md)
2. [02 — Struct Code Generation](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index-derive/docs/02-struct-codegen.md)
3. [03 — Enum Code Generation](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index-derive/docs/03-enum-codegen.md)
4. [04 — Limitations & Future Work](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index-derive/docs/04-limitations-and-future-work.md)
