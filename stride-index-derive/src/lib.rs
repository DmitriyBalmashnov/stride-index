use proc_macro::TokenStream;
use syn::{Data, DeriveInput, parse_macro_input};

mod codegen;
mod enum_gen;
mod model;
mod strategy;
mod struct_gen;

use strategy::{DynamicStrategy, StaticStrategy};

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
