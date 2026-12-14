// stride-index-derive/src/strategy/static_impl.rs

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Generics, Ident, Visibility};

use super::{EnumStrategy, FieldMapping, StructEmissionData, StructStrategy};
use crate::codegen::{
    EnumDeriveCollector, emit_variant_debug_arm, emit_variant_eq_arm, field_decode_step,
    generate_horner_fold, generate_static_view_horner_fold,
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

        FieldMapping {
            spec_field_def: None,
            // Field type is directly BoundedView<#ty> — NO generic __V parameters!
            view_field_def: f.def_token(vis, quote!(#krate::primitives::BoundedView<#ty>)),
            to_view_init: f.init_token(
                quote!(#krate::primitives::BoundedView::new_clamped(#krate::StrideIndex::index(&self.#acc))),
            ),
            from_view_init: f.init_token(
                quote!(#krate::StrideIndex::from_index_unchecked(view.#acc.get())),
            ),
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

    fn view_generics(
        &self,
        _: usize,
        gen_ctx: &GenericsContext,
    ) -> (TokenStream, TokenStream, Option<TokenStream>) {
        // View generics mirror the struct generics directly (e.g. <O, A> or none)
        let struct_generics = gen_ctx.struct_generics.clone();
        let ty_generics = gen_ctx.ty_generics.clone();
        (
            quote!(#struct_generics),
            quote!(#ty_generics),
            gen_ctx.where_clause.clone(),
        )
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
        let view_name = d.view_name;

        let (card_expr, index_expr, to_view_inst, from_view_inst, decodes, constructor) = (
            d.cardinality_expr,
            d.index_expr,
            d.to_view_inst,
            d.from_view_inst,
            d.decodes,
            d.constructor,
        );

        quote! {
            impl #impl_generics #krate::StrideIndex for #name #ty_generics #where_clause {
                // ✅ Projection-free! No <#ty as StrideIndex>::View!
                type View = #view_name #ty_generics;
                const CARDINALITY: ::core::primitive::usize = #card_expr;

                #[inline(always)]
                fn index(&self) -> ::core::primitive::usize {
                    #index_expr
                }

                #[inline(always)]
                fn to_view(&self) -> Self::View {
                    #to_view_inst
                }

                #[inline(always)]
                fn from_view(view: Self::View) -> Self {
                    #from_view_inst
                }

                #[allow(unused_mut, unused_variables)]
                fn from_index_unchecked(index: ::core::primitive::usize) -> Self {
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
        let view_name = format_ident!("{}View", name);
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );

        quote! {
            #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            #vis struct #view_name;

            impl #krate::StrideView for #view_name {
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { 0 }
                #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { 0..1 }
                #[inline(always)] fn set_unchecked(&mut self, _val: ::core::primitive::usize) {}
            }

            impl #impl_generics #krate::StrideIndex for #name #ty_generics #where_clause {
                type View = #view_name;
                const CARDINALITY: ::core::primitive::usize = 1;
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { 0 }
                #[inline(always)] fn from_index_unchecked(_: ::core::primitive::usize) -> Self { Self }
                #[inline(always)] fn to_view(&self) -> Self::View { #view_name }
                #[inline(always)] fn from_view(_: Self::View) -> Self { Self }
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

    fn phantom_view_field(
        &self,
        _: &Visibility,
        _: &GenericsContext,
        _: bool,
    ) -> Option<TokenStream> {
        None
    }

    fn phantom_to_view_init(&self, _: &GenericsContext, _: bool) -> Option<TokenStream> {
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
        view_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        gen_ctx: &GenericsContext,
    ) {
        col.push_unit_variant(name, view_name, var_ident, container, gen_ctx, false);
    }

    fn push_composite_variant(
        &self,
        col: &mut EnumDeriveCollector,
        _: &Visibility,
        name: &Ident,
        view_name: &Ident,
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
        let view_pat = container.wrap_destructure(&quote!(#view_name::#var_ident));

        let var_index_expr = &horner.index_expr;
        let var_card = &horner.cardinality_expr;

        col.index_arms
            .push(quote!(#val_pat => #offset + #var_index_expr));
        col.cardinality_terms.push(var_card.clone());

        // View enum fields are directly BoundedView<#ty>
        let v_fields: Vec<TokenStream> = fields
            .iter()
            .map(|f| {
                let ty = &f.ty;
                f.def_token(&empty_vis, quote!(#krate::primitives::BoundedView<#ty>))
            })
            .collect();
        let v_def = container.wrap_variant_definition(&v_fields);
        col.view_variants.push(quote!(#var_ident #v_def));

        let to_v_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(
                    quote!(#krate::primitives::BoundedView::new_clamped(#krate::StrideIndex::index(#val_id))),
                )
            })
            .collect();
        let to_v_inst = container.wrap_instantiation(&quote!(#view_name::#var_ident), &to_v_inits);
        col.to_view_arms.push(quote!(#val_pat => #to_v_inst));

        let from_v_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote!(#krate::StrideIndex::from_index_unchecked(#val_id.get())))
            })
            .collect();
        let from_v_inst = container.wrap_instantiation(&quote!(#name::#var_ident), &from_v_inits);
        col.from_view_arms.push(quote!(#view_pat => #from_v_inst));

        let field_types: Vec<_> = fields.iter().map(|f| &f.ty).collect();
        let view_val_exprs: Vec<_> = fields
            .iter()
            .map(|f| {
                let id = &f.val_id;
                quote!(#id.get())
            })
            .collect();
        let v_horner = generate_static_view_horner_fold(&field_types, &view_val_exprs);
        col.view_index_arms
            .push(quote!(#view_pat => #offset + #v_horner));

        col.view_debug_arms.push(emit_variant_debug_arm(
            view_name, var_ident, container, fields, false,
        ));
        col.view_eq_arms.push(emit_variant_eq_arm(
            view_name, var_ident, container, fields, false,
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

    fn view_stride_impl(
        &self,
        col: &EnumDeriveCollector,
        name: &Ident,
        view_name: &Ident,
        gen_ctx: &GenericsContext,
        total_cardinality: &TokenStream,
    ) -> TokenStream {
        let krate = stride_index_crate();
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );
        let view_index_arms = &col.view_index_arms;

        quote! {
            impl #impl_generics #krate::StrideView for #view_name #ty_generics #where_clause {
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { match self { #(#view_index_arms,)* } }
                #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { 0..#total_cardinality }
                #[inline(always)] fn set_unchecked(&mut self, val: ::core::primitive::usize) {
                    *self = <#name #ty_generics as #krate::StrideIndex>::from_index_unchecked(val).to_view();
                }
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
        let view_name = format_ident!("{}View", name);
        let (index_arms, to_view_arms, from_view_arms, from_index_branches) = (
            &col.index_arms,
            &col.to_view_arms,
            &col.from_view_arms,
            &col.from_index_branches,
        );

        quote! {
            impl #impl_generics #krate::StrideIndex for #name #ty_generics #where_clause {
                type View = #view_name #ty_generics;
                const CARDINALITY: ::core::primitive::usize = #total_cardinality;
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { match self { #(#index_arms,)* } }
                #[inline(always)] fn to_view(&self) -> Self::View { match self { #(#to_view_arms,)* } }
                #[inline(always)] fn from_view(view: Self::View) -> Self { match view { #(#from_view_arms,)* } }
                #[allow(unused_mut, unused_variables)]
                fn from_index_unchecked(index: ::core::primitive::usize) -> Self {
                    let mut state = index;
                    #(#from_index_branches)*
                    unreachable!()
                }
            }
        }
    }
}
