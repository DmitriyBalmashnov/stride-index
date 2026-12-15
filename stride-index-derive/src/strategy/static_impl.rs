// stride-index-derive/src/strategy/static_impl.rs

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Generics, Ident, Visibility};

use super::{EnumStrategy, FieldMapping, StructEmissionData, StructStrategy};
use crate::codegen::{
    EnumDeriveCollector, emit_variant_debug_arm, emit_variant_eq_arm, field_decode_step,
    generate_horner_fold, generate_static_cursor_horner_fold,
};
use crate::model::{ContainerFields, FieldBinding, GenericsContext, stride_index_crate};

pub struct StaticStrategy;

impl StructStrategy for StaticStrategy {
    fn generics_context<'a>(&self, generics: &'a Generics) -> GenericsContext<'a> {
        GenericsContext::from_syn(generics, "StrideIndex")
    }

    fn map_field(&self, vis: &Visibility, f: &FieldBinding, _: usize) -> FieldMapping {
        let krate = stride_index_crate();
        let (ty, acc) = (&f.ty, f.accessor());

        let cursor_field_ty = quote!(#krate::FlatCursor<#ty>);
        FieldMapping {
            spec_field_def: None,
            // Field type is directly FlatCursor<#ty> — projection-free & 1-usize!
            cursor_field_def: f.def_token(vis, cursor_field_ty.clone()),
            cursor_field_ty,
            // Bridge through `usize` rather than `StrideCursor::from_item`/`item` so rust-analyzer's
            // proc-macro negative const-generic lowering bug (e.g. `BoundedI32<-1, 1>` -> `<0, 1>`)
            // does not cause false-positive E0308 mismatches inside the derive expansion.
            from_item_init: f.init_token(quote!(#krate::FlatCursor::new_clamped(
                #krate::StrideIndex::index(&item.#acc)
            ))),
            item_init: f.init_token(quote!(#krate::StrideIndex::from_index(self.#acc.get()))),
            spec_from_cursor_init: None,
            decode_step: field_decode_step(&f.ty, &f.val_id, None),
            read_accessor: quote!(&self.#acc),
            mut_accessor: quote!(&mut self.#acc),
            spec_accessor: None,
        }
    }

    fn spec_block(
        &self,
        _: &Visibility,
        _: &Ident,
        _: &GenericsContext,
        _: &ContainerFields,
        _: &[FieldBinding],
        _: &[TokenStream],
    ) -> Option<TokenStream> {
        None
    }

    fn cursor_generics(
        &self,
        _: usize,
        gen_ctx: &GenericsContext,
    ) -> (TokenStream, TokenStream, Option<TokenStream>) {
        // Cursor generics mirror the struct generics directly (e.g. <O, A> or none)
        let struct_generics = gen_ctx.struct_generics.clone();
        let ty_generics = gen_ctx.ty_generics.clone();
        (
            quote!(#struct_generics),
            quote!(#ty_generics),
            gen_ctx.where_clause.clone(),
        )
    }

    fn cursor_spec_type(&self, _: &Ident, _: &GenericsContext) -> TokenStream {
        quote!(())
    }

    fn cursor_spec_body(
        &self,
        _: &Ident,
        _: &GenericsContext,
        _: &ContainerFields,
        _: &[TokenStream],
    ) -> TokenStream {
        quote!(())
    }

    fn trait_impl(
        &self,
        name: &Ident,
        gen_ctx: &GenericsContext,
        _: &ContainerFields,
        _: &[FieldBinding],
        d: &StructEmissionData,
    ) -> TokenStream {
        let krate = stride_index_crate();
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );
        let cursor_name = d.cursor_name;

        let (card_expr, index_expr, decodes, constructor) = (
            d.cardinality_expr,
            d.index_expr,
            d.decodes,
            d.constructor,
        );

        quote! {
            impl #impl_generics #krate::StrideIndex for #name #ty_generics #where_clause {
                type Cursor = #cursor_name #ty_generics;
                const CARDINALITY: ::core::primitive::usize = #card_expr;

                #[inline(always)]
                fn index(&self) -> ::core::primitive::usize {
                    #index_expr
                }

                #[allow(unused_mut, unused_variables)]
                fn from_index(index: ::core::primitive::usize) -> Self {
                    ::core::debug_assert!(
                        index < Self::CARDINALITY,
                        "StrideIndex::from_index: index {} out of bounds for cardinality {}",
                        index,
                        Self::CARDINALITY
                    );
                    let mut state = index;
                    #(#decodes)*
                    #constructor
                }
            }
        }
    }

    fn unit_struct_impl(
        &self,
        vis: &Visibility,
        name: &Ident,
        gen_ctx: &GenericsContext,
    ) -> TokenStream {
        let krate = stride_index_crate();
        let cursor_name = format_ident!("{}Cursor", name);
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );

        quote! {
            #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            #vis struct #cursor_name;

            impl #impl_generics #krate::StrideCursor for #cursor_name #where_clause {
                type Item = #name #ty_generics;
                type Spec = ();
                #[inline(always)] fn from_item(_: &Self::Item, _: ()) -> Self { #cursor_name }
                #[inline(always)] fn from_index(index: ::core::primitive::usize, _: ()) -> Self {
                    ::core::debug_assert!(index < 1, "StrideCursor::from_index: index {} out of bounds for cardinality 1", index);
                    #cursor_name
                }
                #[inline(always)] fn spec(&self) -> () {}
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { 0 }
                #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { 0..1 }
                #[inline(always)] fn set(&mut self, val: ::core::primitive::usize) {
                    ::core::debug_assert!(val < 1, "StrideCursor::set: index {} out of bounds for cardinality 1", val);
                }
                #[inline(always)] fn item(&self) -> Self::Item { #name }
            }

            impl #impl_generics #krate::StrideIndex for #name #ty_generics #where_clause {
                type Cursor = #cursor_name;
                const CARDINALITY: ::core::primitive::usize = 1;
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { 0 }
                #[inline(always)] fn from_index(index: ::core::primitive::usize) -> Self {
                    ::core::debug_assert!(index < 1, "StrideIndex::from_index: index {} out of bounds for cardinality 1", index);
                    Self
                }
            }
        }
    }

    fn phantom_spec_field(
        &self,
        _: &Visibility,
        _: &GenericsContext,
        _: bool,
    ) -> Option<TokenStream> {
        None
    }

    fn phantom_cursor_field(
        &self,
        _: &Visibility,
        _: &GenericsContext,
        _: bool,
    ) -> Option<TokenStream> {
        None
    }

    fn phantom_to_cursor_init(&self, _: &GenericsContext, _: bool) -> Option<TokenStream> {
        None
    }
}

impl EnumStrategy for StaticStrategy {
    fn generics_context<'a>(&self, generics: &'a Generics) -> GenericsContext<'a> {
        GenericsContext::from_syn(generics, "StrideIndex")
    }

    fn push_unit_variant(
        &self,
        col: &mut EnumDeriveCollector,
        name: &Ident,
        cursor_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        gen_ctx: &GenericsContext,
    ) {
        col.push_unit_variant(name, cursor_name, var_ident, container, gen_ctx, false);
    }

    fn push_composite_variant(
        &self,
        col: &mut EnumDeriveCollector,
        _: &Visibility,
        name: &Ident,
        cursor_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        _: &GenericsContext,
    ) {
        let krate = stride_index_crate();
        let empty_vis: syn::Visibility = syn::parse_quote!();
        let fields = container.bindings();

        let field_data: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                (&f.ty, quote!(#val_id), None)
            })
            .collect();
        let horner = generate_horner_fold(&field_data);
        let offset = col.current_offset();
        let val_pat = container.wrap_destructure(&quote!(#name::#var_ident));
        let cursor_pat = container.wrap_destructure(&quote!(#cursor_name::#var_ident));

        let var_index_expr = &horner.index_expr;
        let var_card = &horner.cardinality_expr;

        col.index_arms
            .push(quote!(#val_pat => #offset + #var_index_expr));
        col.cardinality_terms.push(var_card.clone());

        // Cursor enum fields are directly FlatCursor<#ty>
        let c_fields: Vec<TokenStream> = fields
            .iter()
            .map(|f| {
                let ty = &f.ty;
                f.def_token(&empty_vis, quote!(#krate::FlatCursor<#ty>))
            })
            .collect();
        let c_def = container.wrap_variant_definition(&c_fields);
        col.cursor_variants.push(quote!(#var_ident #c_def));

        let to_c_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote!(#krate::FlatCursor::new_clamped(
                    #krate::StrideIndex::index(#val_id)
                )))
            })
            .collect();
        let to_c_inst =
            container.wrap_instantiation(&quote!(#cursor_name::#var_ident), &to_c_inits);
        col.to_cursor_arms.push(quote!(#val_pat => #to_c_inst));

        let from_c_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote!(#krate::StrideIndex::from_index(#val_id.get())))
            })
            .collect();
        let from_c_inst = container.wrap_instantiation(&quote!(#name::#var_ident), &from_c_inits);
        col.from_cursor_arms
            .push(quote!(#cursor_pat => #from_c_inst));

        let field_types: Vec<_> = fields.iter().map(|f| &f.ty).collect();
        let cursor_val_exprs: Vec<_> = fields
            .iter()
            .map(|f| {
                let id = &f.val_id;
                quote!(#id.get())
            })
            .collect();
        let c_horner = generate_static_cursor_horner_fold(&field_types, &cursor_val_exprs);
        col.cursor_index_arms
            .push(quote!(#cursor_pat => #offset + #c_horner));

        col.cursor_debug_arms.push(emit_variant_debug_arm(
            cursor_name,
            var_ident,
            container,
            fields,
            false,
        ));
        col.cursor_eq_arms.push(emit_variant_eq_arm(
            cursor_name,
            var_ident,
            container,
            fields,
            false,
        ));

        let decodes: Vec<_> = fields
            .iter()
            .rev()
            .map(|f| field_decode_step(&f.ty, &f.val_id, None))
            .collect();
        let cons_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote!(#val_id))
            })
            .collect();
        let cons = container.wrap_instantiation(&quote!(#name::#var_ident), &cons_inits);

        col.from_index_branches.push(quote! {
            let card = #var_card;
            if state < card {
                #(#decodes)*
                return #cons;
            }
            state -= card;
        });

        col.previous_cards.push(var_card.clone());
    }

    fn spec_block(
        &self,
        _: &EnumDeriveCollector,
        _: &Visibility,
        _: &Ident,
        _: &GenericsContext,
    ) -> Option<TokenStream> {
        None
    }

    fn cursor_stride_impl(
        &self,
        col: &EnumDeriveCollector,
        name: &Ident,
        cursor_name: &Ident,
        gen_ctx: &GenericsContext,
        total_cardinality: &TokenStream,
    ) -> TokenStream {
        let krate = stride_index_crate();
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );
        let (cursor_index_arms, to_cursor_arms, from_cursor_arms) = (
            &col.cursor_index_arms,
            &col.to_cursor_arms,
            &col.from_cursor_arms,
        );

        quote! {
            impl #impl_generics #krate::StrideCursor for #cursor_name #ty_generics #where_clause {
                type Item = #name #ty_generics;
                type Spec = ();
                #[inline(always)] fn from_item(item: &Self::Item, _: ()) -> Self { match item { #(#to_cursor_arms,)* } }
                #[inline(always)] fn from_index(index: ::core::primitive::usize, _: ()) -> Self {
                    Self::from_item(&<#name #ty_generics as #krate::StrideIndex>::from_index(index), ())
                }
                #[inline(always)] fn spec(&self) -> () {}
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { match self { #(#cursor_index_arms,)* } }
                #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { 0..#total_cardinality }
                #[inline(always)] fn set(&mut self, val: ::core::primitive::usize) {
                    *self = Self::from_index(val, ());
                }
                #[inline(always)] fn item(&self) -> Self::Item { match self { #(#from_cursor_arms,)* } }
            }
        }
    }

    fn trait_impl(
        &self,
        col: &EnumDeriveCollector,
        name: &Ident,
        gen_ctx: &GenericsContext,
        total_cardinality: &TokenStream,
    ) -> TokenStream {
        let krate = stride_index_crate();
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );
        let cursor_name = format_ident!("{}Cursor", name);
        let (index_arms, from_index_branches) = (&col.index_arms, &col.from_index_branches);

        quote! {
            impl #impl_generics #krate::StrideIndex for #name #ty_generics #where_clause {
                type Cursor = #cursor_name #ty_generics;
                const CARDINALITY: ::core::primitive::usize = #total_cardinality;
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { match self { #(#index_arms,)* } }
                #[allow(unused_mut, unused_variables)]
                fn from_index(index: ::core::primitive::usize) -> Self {
                    ::core::debug_assert!(
                        index < Self::CARDINALITY,
                        "StrideIndex::from_index: index {} out of bounds for cardinality {}",
                        index,
                        Self::CARDINALITY
                    );
                    let mut state = index;
                    #(#from_index_branches)*
                    unreachable!()
                }
            }
        }
    }
}
