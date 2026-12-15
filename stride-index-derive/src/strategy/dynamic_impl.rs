use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Generics, Ident, Visibility};

use super::{EnumStrategy, FieldMapping, StructEmissionData, StructStrategy};
use crate::codegen::{
    EnumDeriveCollector, emit_struct_debug, emit_struct_hash, emit_struct_partial_eq,
    emit_variant_debug_arm, emit_variant_eq_arm, field_decode_step, generate_cursor_mixed_radix,
    generate_horner_fold, to_snake_case,
};
use crate::model::{
    ContainerFields, FieldBinding, GenericsContext, serde_spec_attrs, stride_index_crate,
};

pub struct DynamicStrategy;

impl StructStrategy for DynamicStrategy {
    fn generics_context<'a>(&self, generics: &'a Generics) -> GenericsContext<'a> {
        GenericsContext::from_syn(generics, "DynStrideIndex")
    }

    fn map_field(&self, vis: &Visibility, f: &FieldBinding, _: usize) -> FieldMapping {
        let krate = stride_index_crate();
        let (ty, acc) = (&f.ty, f.accessor());
        let spec_acc = quote!(&spec.#acc);

        let cursor_field_ty = quote!(<#ty as #krate::DynStrideIndex>::Cursor);
        FieldMapping {
            spec_field_def: Some(f.def_token(vis, quote!(<#ty as #krate::DynStrideIndex>::Spec))),
            cursor_field_def: f.def_token(vis, cursor_field_ty.clone()),
            cursor_field_ty,
            from_item_init: f.init_token(
                quote!(<<#ty as #krate::DynStrideIndex>::Cursor as #krate::StrideCursor>::from_item(&item.#acc, spec.#acc)),
            ),
            item_init: f.init_token(quote!(#krate::StrideCursor::item(&self.#acc))),
            spec_from_cursor_init: Some(f.init_token(quote!(#krate::StrideCursor::spec(&self.#acc)))),
            decode_step: field_decode_step(&f.ty, &f.val_id, Some(&spec_acc)),
            read_accessor: quote!(&self.#acc),
            mut_accessor: quote!(&mut self.#acc),
            spec_accessor: Some(spec_acc),
        }
    }

    fn spec_block(
        &self,
        vis: &Visibility,
        name: &Ident,
        gen_ctx: &GenericsContext,
        container: &ContainerFields,
        fields: &[FieldBinding],
        spec_fields: &[TokenStream],
    ) -> Option<TokenStream> {
        let krate = stride_index_crate();
        let spec_name = format_ident!("{}Spec", name);
        let struct_generics = &gen_ctx.struct_generics;
        let impl_generics = &gen_ctx.impl_generics;
        let ty_generics = &gen_ctx.ty_generics;
        let where_clause = &gen_ctx.where_clause;
        let bound_types: Vec<TokenStream> = fields
            .iter()
            .map(|f| {
                let ty = &f.ty;
                quote!(<#ty as #krate::DynStrideIndex>::Spec)
            })
            .collect();
        let serde_attrs = serde_spec_attrs(gen_ctx.is_generic, &bound_types);
        let spec_def =
            container.emit_struct_def(vis, &spec_name, struct_generics, where_clause, spec_fields);
        let spec_debug = emit_struct_debug(&spec_name, container, fields);
        let spec_eq = emit_struct_partial_eq(container, fields);
        let spec_hash = emit_struct_hash(fields);

        Some(quote! {
            #serde_attrs
            #spec_def
            impl #impl_generics ::core::marker::Copy for #spec_name #ty_generics #where_clause {}
            impl #impl_generics ::core::clone::Clone for #spec_name #ty_generics #where_clause {
                #[inline(always)]
                fn clone(&self) -> Self { *self }
            }
            impl #impl_generics ::core::fmt::Debug for #spec_name #ty_generics #where_clause { fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result { #spec_debug } }
            impl #impl_generics ::core::cmp::PartialEq for #spec_name #ty_generics #where_clause { fn eq(&self, other: &Self) -> ::core::primitive::bool { #spec_eq } }
            impl #impl_generics ::core::cmp::Eq for #spec_name #ty_generics #where_clause {}
            impl #impl_generics ::core::hash::Hash for #spec_name #ty_generics #where_clause {
                fn hash<__H: ::core::hash::Hasher>(&self, state: &mut __H) { #spec_hash }
            }
        })
    }

    fn cursor_generics(
        &self,
        _: usize,
        gen_ctx: &GenericsContext,
    ) -> (TokenStream, TokenStream, Option<TokenStream>) {
        let struct_generics = &gen_ctx.struct_generics;
        let ty_generics = &gen_ctx.ty_generics;
        (
            quote!(#struct_generics),
            quote!(#ty_generics),
            gen_ctx.where_clause.clone(),
        )
    }

    fn cursor_spec_type(&self, spec_name: &Ident, gen_ctx: &GenericsContext) -> TokenStream {
        let ty_generics = &gen_ctx.ty_generics;
        quote!(#spec_name #ty_generics)
    }

    fn cursor_spec_body(
        &self,
        spec_name: &Ident,
        gen_ctx: &GenericsContext,
        container: &ContainerFields,
        spec_from_cursor_inits: &[TokenStream],
    ) -> TokenStream {
        let inits: Vec<_> = spec_from_cursor_inits
            .iter()
            .cloned()
            .chain(gen_ctx.phantom_init(container.is_named()))
            .collect();
        container.wrap_instantiation(&quote!(#spec_name), &inits)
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
        let (spec_name, cursor_name) = (d.spec_name, d.cursor_name);
        let (card_expr, index_expr, decodes, constructor) = (
            d.cardinality_expr,
            d.index_expr,
            d.decodes,
            d.constructor,
        );

        quote! {
            impl #impl_generics #krate::DynStrideIndex for #name #ty_generics #where_clause {
                type Spec = #spec_name #ty_generics;
                type Cursor = #cursor_name #ty_generics;
                #[inline(always)] fn cardinality(spec: &Self::Spec) -> ::core::primitive::usize { #card_expr }
                #[inline(always)] fn index_with(&self, spec: &Self::Spec) -> ::core::primitive::usize { #index_expr }
                #[allow(unused_mut, unused_variables)]
                fn from_index_with(index: ::core::primitive::usize, spec: &Self::Spec) -> Self {
                    ::core::debug_assert!(
                        index < Self::cardinality(spec),
                        "DynStrideIndex::from_index_with: index {} out of bounds for cardinality {}",
                        index,
                        Self::cardinality(spec)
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
        let spec_name = format_ident!("{}Spec", name);
        let cursor_name = format_ident!("{}Cursor", name);
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );

        let serde_attrs = serde_spec_attrs(false, &[]);

        quote! {
            #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            #serde_attrs
            #vis struct #spec_name;
            #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            #vis struct #cursor_name;
            impl #impl_generics #krate::StrideCursor for #cursor_name #where_clause {
                type Item = #name #ty_generics;
                type Spec = #spec_name #ty_generics;
                #[inline(always)] fn from_item(_: &Self::Item, _: Self::Spec) -> Self { #cursor_name }
                #[inline(always)] fn from_index(index: ::core::primitive::usize, _: Self::Spec) -> Self {
                    ::core::debug_assert!(index < 1, "StrideCursor::from_index: index {} out of bounds for cardinality 1", index);
                    #cursor_name
                }
                #[inline(always)] fn spec(&self) -> Self::Spec { #spec_name }
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { 0 }
                #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { 0..1 }
                #[inline(always)] fn set(&mut self, val: ::core::primitive::usize) {
                    ::core::debug_assert!(val < 1, "StrideCursor::set: index {} out of bounds for cardinality 1", val);
                }
                #[inline(always)] fn item(&self) -> Self::Item { #name }
            }
            impl #impl_generics #krate::DynStrideIndex for #name #ty_generics #where_clause {
                type Spec = #spec_name #ty_generics;
                type Cursor = #cursor_name #ty_generics;
                #[inline(always)] fn cardinality(_: &Self::Spec) -> ::core::primitive::usize { 1 }
                #[inline(always)] fn index_with(&self, _: &Self::Spec) -> ::core::primitive::usize { 0 }
                #[inline(always)] fn from_index_with(index: ::core::primitive::usize, _: &Self::Spec) -> Self {
                    ::core::debug_assert!(index < 1, "DynStrideIndex::from_index_with: index {} out of bounds for cardinality 1", index);
                    Self
                }
            }
        }
    }

    fn phantom_spec_field(
        &self,
        vis: &Visibility,
        gen_ctx: &GenericsContext,
        is_named: bool,
    ) -> Option<TokenStream> {
        #[cfg(feature = "serde")]
        let attrs = quote!(#[serde(skip)]);
        #[cfg(not(feature = "serde"))]
        let attrs = TokenStream::new();
        gen_ctx.phantom_def_with_attrs(vis, is_named, attrs)
    }

    fn phantom_cursor_field(
        &self,
        vis: &Visibility,
        gen_ctx: &GenericsContext,
        is_named: bool,
    ) -> Option<TokenStream> {
        gen_ctx.phantom_def(vis, is_named)
    }

    fn phantom_to_cursor_init(
        &self,
        gen_ctx: &GenericsContext,
        is_named: bool,
    ) -> Option<TokenStream> {
        gen_ctx.phantom_init(is_named)
    }
}

impl EnumStrategy for DynamicStrategy {
    fn generics_context<'a>(&self, generics: &'a Generics) -> GenericsContext<'a> {
        GenericsContext::from_syn(generics, "DynStrideIndex")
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
        col.push_unit_variant(name, cursor_name, var_ident, container, gen_ctx, true);
    }

    fn push_composite_variant(
        &self,
        col: &mut EnumDeriveCollector,
        vis: &Visibility,
        name: &Ident,
        cursor_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        gen_ctx: &GenericsContext,
    ) {
        let krate = stride_index_crate();
        let empty_vis: syn::Visibility = syn::parse_quote!();
        let fields = container.bindings();
        let var_spec_field = format_ident!("{}_spec", to_snake_case(&var_ident.to_string()));
        let spec_name = format_ident!("{}Spec", name);
        let ty_generics = &gen_ctx.ty_generics;

        let get_spec_access = |f: &FieldBinding| -> TokenStream {
            if container.is_named() {
                let id = f.ident.as_ref().unwrap();
                quote!(&spec.#var_spec_field.#id)
            } else if fields.len() == 1 {
                quote!(&spec.#var_spec_field)
            } else {
                let idx = syn::Index::from(f.index);
                quote!(&spec.#var_spec_field.#idx)
            }
        };

        if container.is_named() {
            let sub_spec_name = format_ident!("{}{}Spec", name, var_ident);
            let sub_spec_fields: Vec<_> = fields
                .iter()
                .map(|f| {
                    let id = f.ident.as_ref().unwrap();
                    let ty = &f.ty;
                    quote!(pub #id: <#ty as #krate::DynStrideIndex>::Spec)
                })
                .collect();

            let sub_serde_attrs = serde_spec_attrs(false, &[]);
            col.sub_spec_struct_defs.push(quote! {
                #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
                #sub_serde_attrs
                #vis struct #sub_spec_name { #(#sub_spec_fields),* }
            });
            col.spec_struct_fields
                .push(quote!(pub #var_spec_field: #sub_spec_name));
            col.spec_bound_types.push(quote!(#sub_spec_name));

            let c_fields: Vec<TokenStream> = fields
                .iter()
                .map(|f| {
                    let ty = &f.ty;
                    f.def_token(&empty_vis, quote!(<#ty as #krate::DynStrideIndex>::Cursor))
                })
                .chain([
                    quote!(__offset: ::core::primitive::usize),
                    quote!(__total: ::core::primitive::usize),
                    quote!(__spec: #spec_name #ty_generics),
                ])
                .collect();
            col.cursor_variants
                .push(quote!(#var_ident { #(#c_fields),* }));
        } else {
            let spec_types: Vec<_> = fields
                .iter()
                .map(|f| {
                    let ty = &f.ty;
                    quote!(<#ty as #krate::DynStrideIndex>::Spec)
                })
                .collect();
            col.spec_bound_types.extend(spec_types.iter().cloned());
            if fields.len() == 1 {
                col.spec_struct_fields
                    .push(quote!(pub #var_spec_field: #(#spec_types)*));
            } else {
                col.spec_struct_fields
                    .push(quote!(pub #var_spec_field: ( #(#spec_types),* )));
            }

            let c_types: Vec<TokenStream> = fields
                .iter()
                .map(|f| {
                    let ty = &f.ty;
                    quote!(<#ty as #krate::DynStrideIndex>::Cursor)
                })
                .chain([
                    quote!(::core::primitive::usize),
                    quote!(::core::primitive::usize),
                    quote!(#spec_name #ty_generics),
                ])
                .collect();
            col.cursor_variants.push(quote!(#var_ident ( #(#c_types),* )));
        }

        let field_data: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                let spec_acc = get_spec_access(f);
                (&f.ty, quote!(#val_id), Some(spec_acc))
            })
            .collect();
        let horner = generate_horner_fold(&field_data);
        let offset = col.current_offset();
        let val_pat = container.wrap_destructure(&quote!(#name::#var_ident));

        let var_index_expr = &horner.index_expr;
        let var_card = &horner.cardinality_expr;

        col.index_arms
            .push(quote!(#val_pat => #offset + #var_index_expr));
        col.cardinality_terms.push(var_card.clone());

        let to_c_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                let ty = &f.ty;
                let spec_acc = get_spec_access(f);
                f.init_token(quote!(<<#ty as #krate::DynStrideIndex>::Cursor as #krate::StrideCursor>::from_item(#val_id, *#spec_acc)))
            })
            .chain([
                if container.is_named() {
                    quote!(__offset: #offset)
                } else {
                    quote!(#offset)
                },
                if container.is_named() {
                    quote!(__total: <#name #ty_generics as #krate::DynStrideIndex>::cardinality(spec))
                } else {
                    quote!(<#name #ty_generics as #krate::DynStrideIndex>::cardinality(spec))
                },
                if container.is_named() {
                    quote!(__spec: *spec)
                } else {
                    quote!(*spec)
                },
            ])
            .collect();
        let to_c_inst =
            container.wrap_instantiation(&quote!(#cursor_name::#var_ident), &to_c_inits);
        col.to_cursor_arms.push(quote!(#val_pat => #to_c_inst));

        let from_c_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote!(#krate::StrideCursor::item(#val_id)))
            })
            .collect();
        let from_c_inst = container.wrap_instantiation(&quote!(#name::#var_ident), &from_c_inits);

        let val_ids: Vec<_> = fields.iter().map(|f| &f.val_id).collect();
        let read_accs: Vec<_> = val_ids.iter().map(|v| quote!(#v)).collect();
        let radix = generate_cursor_mixed_radix(&read_accs, &read_accs);
        let dynamic_horner = radix.index_expr;

        if container.is_named() {
            let orig_ids: Vec<_> = fields.iter().map(|f| f.ident.as_ref().unwrap()).collect();
            col.from_cursor_arms.push(
                quote!(#cursor_name::#var_ident { #(#orig_ids: #val_ids),*, .. } => #from_c_inst),
            );
            col.cursor_index_arms.push(
                quote!(#cursor_name::#var_ident { #(#orig_ids: #val_ids),*, __offset, .. } => *__offset + #dynamic_horner),
            );
            col.cursor_range_arms
                .push(quote!(#cursor_name::#var_ident { __total, .. } => 0..*__total));
            col.cursor_spec_arms
                .push(quote!(#cursor_name::#var_ident { __spec, .. } => *__spec));
        } else {
            col.from_cursor_arms.push(
                quote!(#cursor_name::#var_ident ( #(#val_ids,)* _offset, _total, _spec ) => #from_c_inst),
            );
            col.cursor_index_arms.push(
                quote!(#cursor_name::#var_ident ( #(#val_ids,)* _offset, _total, _spec ) => *_offset + #dynamic_horner),
            );
            col.cursor_range_arms
                .push(quote!(#cursor_name::#var_ident ( .., _total, _spec ) => 0..*_total));
            col.cursor_spec_arms
                .push(quote!(#cursor_name::#var_ident ( .., _spec ) => *_spec));
        }

        col.cursor_debug_arms.push(emit_variant_debug_arm(
            cursor_name,
            var_ident,
            container,
            fields,
            true,
        ));
        col.cursor_eq_arms.push(emit_variant_eq_arm(
            cursor_name,
            var_ident,
            container,
            fields,
            true,
        ));

        let decodes: Vec<_> = fields
            .iter()
            .rev()
            .map(|f| {
                let (val_id, spec_acc) = (&f.val_id, get_spec_access(f));
                field_decode_step(&f.ty, val_id, Some(&spec_acc))
            })
            .collect();
        let cons_inits: Vec<_> = fields
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote!(#val_id))
            })
            .collect();
        let cons = container.wrap_instantiation(&quote!(#name::#var_ident), &cons_inits);
        let var_card = &horner.cardinality_expr;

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
        col: &EnumDeriveCollector,
        vis: &Visibility,
        name: &Ident,
        gen_ctx: &GenericsContext,
    ) -> Option<TokenStream> {
        let spec_name = format_ident!("{}Spec", name);
        let struct_generics = &gen_ctx.struct_generics;
        let where_clause = &gen_ctx.where_clause;
        let (sub_specs, spec_fields) = (&col.sub_spec_struct_defs, &col.spec_struct_fields);
        let serde_attrs = serde_spec_attrs(gen_ctx.is_generic, &col.spec_bound_types);
        Some(quote! {
            #(#sub_specs)*
            #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            #serde_attrs
            #vis struct #spec_name #struct_generics #where_clause { #(#spec_fields),* }
        })
    }

    fn cursor_stride_impl(
        &self,
        col: &EnumDeriveCollector,
        name: &Ident,
        cursor_name: &Ident,
        gen_ctx: &GenericsContext,
        _: &TokenStream,
    ) -> TokenStream {
        let krate = stride_index_crate();
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );
        let spec_name = format_ident!("{}Spec", name);
        let (
            cursor_index_arms,
            cursor_range_arms,
            cursor_spec_arms,
            to_cursor_arms,
            from_cursor_arms,
        ) = (
            &col.cursor_index_arms,
            &col.cursor_range_arms,
            &col.cursor_spec_arms,
            &col.to_cursor_arms,
            &col.from_cursor_arms,
        );

        quote! {
            impl #impl_generics #krate::StrideCursor for #cursor_name #ty_generics #where_clause {
                type Item = #name #ty_generics;
                type Spec = #spec_name #ty_generics;
                #[inline(always)]
                #[allow(unused_variables)]
                fn from_item(item: &Self::Item, spec: Self::Spec) -> Self {
                    let spec = &spec;
                    match item { #(#to_cursor_arms,)* }
                }
                #[inline(always)]
                fn from_index(index: ::core::primitive::usize, spec: Self::Spec) -> Self {
                    Self::from_item(
                        &<#name #ty_generics as #krate::DynStrideIndex>::from_index_with(index, &spec),
                        spec,
                    )
                }
                #[inline(always)] fn spec(&self) -> Self::Spec { match self { #(#cursor_spec_arms,)* } }
                #[inline(always)] fn index(&self) -> ::core::primitive::usize { match self { #(#cursor_index_arms,)* } }
                #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { match self { #(#cursor_range_arms,)* } }
                #[inline(always)] fn set(&mut self, val: ::core::primitive::usize) {
                    let spec = self.spec();
                    *self = Self::from_index(val, spec);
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
        let spec_name = format_ident!("{}Spec", name);
        let cursor_name = format_ident!("{}Cursor", name);
        let (impl_generics, ty_generics, where_clause) = (
            &gen_ctx.impl_generics,
            &gen_ctx.ty_generics,
            &gen_ctx.where_clause,
        );
        let (index_arms, from_index_branches) = (&col.index_arms, &col.from_index_branches);

        quote! {
            impl #impl_generics #krate::DynStrideIndex for #name #ty_generics #where_clause {
                type Spec = #spec_name #ty_generics;
                type Cursor = #cursor_name #ty_generics;
                #[inline(always)]
                #[allow(unused_variables)]
                fn cardinality(spec: &Self::Spec) -> ::core::primitive::usize { #total_cardinality }
                #[inline(always)]
                #[allow(unused_variables)]
                fn index_with(&self, spec: &Self::Spec) -> ::core::primitive::usize { match self { #(#index_arms,)* } }
                #[allow(unused_mut, unused_variables)]
                fn from_index_with(index: ::core::primitive::usize, spec: &Self::Spec) -> Self {
                    ::core::debug_assert!(
                        index < Self::cardinality(spec),
                        "DynStrideIndex::from_index_with: index {} out of bounds for cardinality {}",
                        index,
                        Self::cardinality(spec)
                    );
                    let mut state = index;
                    #(#from_index_branches)*
                    unreachable!()
                }
            }
        }
    }
}
