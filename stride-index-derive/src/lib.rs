//! Procedural derive macros for [`stride-index`](https://crates.io/crates/stride-index).
//!
//! Prefer depending on `stride-index` directly (which re-exports `#[derive(StrideIndex)]`
//! and `#[derive(DynStrideIndex)]` behind its default `derive` feature).
//!
//! ---
#![doc = include_str!("../docs/README.md")]
#![doc = "\n---\n"]
#![doc = include_str!("../docs/01-modeling-and-generics.md")]
#![doc = "\n---\n"]
#![doc = include_str!("../docs/02-struct-codegen.md")]
#![doc = "\n---\n"]
#![doc = include_str!("../docs/03-enum-codegen.md")]
#![doc = "\n---\n"]
#![doc = include_str!("../docs/04-limitations-and-future-work.md")]

use proc_macro::TokenStream;
use syn::{Data, DeriveInput, parse_macro_input};

mod codegen;
mod enum_gen;
mod model;
mod strategy;
mod struct_gen;

use strategy::{DynamicStrategy, StaticStrategy};

/// Derives `StrideIndex` and generates a companion `<Type>Cursor` implementing `StrideCursor`
/// in the same module with the same visibility.
///
/// Supports named structs, tuple structs, unit structs, and enums (unit, tuple, and struct variants).
/// Unions are not supported.
#[proc_macro_derive(StrideIndex)]
pub fn derive_static_stride_index(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let expanded = match &input.data {
        Data::Struct(s) => {
            struct_gen::impl_struct(StaticStrategy, &input.vis, &input.ident, &input.generics, s)
        }
        Data::Enum(e) => {
            enum_gen::impl_enum(StaticStrategy, &input.vis, &input.ident, &input.generics, e)
        }
        Data::Union(u) => Err(syn::Error::new_spanned(
            u.union_token,
            "StrideIndex does not support Union types",
        )),
    };

    match expanded {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

/// Derives `DynStrideIndex` and generates companion types in the same module with the same visibility:
/// `<Type>Cursor` (implementing `StrideCursor`), `<Type>Spec`, and — for enums — `<Type><Variant>Spec`
/// for each non-unit variant.
///
/// Supports named structs, tuple structs, unit structs, and enums whose fields implement
/// `DynStrideIndex` (including any static `StrideIndex` type via the blanket implementation).
/// Unions are not supported.
#[proc_macro_derive(DynStrideIndex)]
pub fn derive_dynamic_stride_index(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let expanded = match &input.data {
        Data::Struct(s) => struct_gen::impl_struct(
            DynamicStrategy,
            &input.vis,
            &input.ident,
            &input.generics,
            s,
        ),
        Data::Enum(e) => enum_gen::impl_enum(
            DynamicStrategy,
            &input.vis,
            &input.ident,
            &input.generics,
            e,
        ),
        Data::Union(u) => Err(syn::Error::new_spanned(
            u.union_token,
            "DynStrideIndex does not support Union types",
        )),
    };

    match expanded {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}
