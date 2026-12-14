use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{DataEnum, Generics, Ident, Visibility};

use crate::codegen::{EnumDeriveCollector, emit_view_boilerplate};
use crate::model::ContainerFields;
use crate::strategy::EnumStrategy;

pub fn impl_enum(
    strategy: impl EnumStrategy,
    vis: &Visibility,
    name: &Ident,
    generics: &Generics,
    data_enum: &DataEnum,
) -> syn::Result<TokenStream> {
    if data_enum.variants.is_empty() {
        return Err(syn::Error::new_spanned(
            name,
            "StrideIndex cannot be derived for empty enums",
        ));
    }

    let gen_ctx = strategy.generics_context(generics);
    let view_name = format_ident!("{}View", name);
    let mut col = EnumDeriveCollector::default();

    for variant in &data_enum.variants {
        let (var_ident, container) = (&variant.ident, ContainerFields::from_syn(&variant.fields));
        if container.is_unit() {
            strategy.push_unit_variant(&mut col, name, &view_name, var_ident, &container, &gen_ctx);
        } else {
            strategy.push_composite_variant(
                &mut col,
                vis,
                name,
                &view_name,
                var_ident,
                &container,
                &gen_ctx,
            );
        }
    }

    let cardinality_terms = &col.cardinality_terms;
    let total_cardinality = if cardinality_terms.is_empty() {
        quote! { 0usize }
    } else {
        quote! { 0usize #(.checked_add(#cardinality_terms).expect("StrideIndex: Enum cardinality overflowed usize capacity"))* }
    };
    let spec_block = strategy.spec_block(&col, vis, name, &gen_ctx);
    let view_stride_impl =
        strategy.view_stride_impl(&col, name, &view_name, &gen_ctx, &total_cardinality);
    let trait_impl = strategy.trait_impl(&col, name, &gen_ctx, &total_cardinality);

    let (impl_generics, ty_generics, where_clause) = (
        &gen_ctx.impl_generics,
        &gen_ctx.ty_generics,
        &gen_ctx.where_clause,
    );
    let (view_variants, view_debug_arms, view_eq_arms) =
        (&col.view_variants, &col.view_debug_arms, &col.view_eq_arms);

    let view_boilerplate = emit_view_boilerplate(
        &view_name,
        &quote!(#impl_generics),
        &quote!(#ty_generics),
        where_clause,
        &quote!(match self { #(#view_debug_arms,)* }),
        &quote!(match (self, other) { #(#view_eq_arms,)* _ => false }),
    );

    Ok(quote! {
        #spec_block
        #vis enum #view_name #impl_generics #where_clause { #(#view_variants),* }
        #view_boilerplate
        #view_stride_impl
        #trait_impl
    })
}
