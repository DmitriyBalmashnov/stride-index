use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{DataStruct, Generics, Ident, Visibility};

use crate::codegen::{
    FieldSequence, emit_struct_debug, emit_struct_partial_eq, emit_view_boilerplate,
    generate_horner_fold,
};
use crate::model::{ContainerFields, stride_index_crate};
use crate::strategy::{FieldMapping, StructEmissionData, StructStrategy};

pub fn impl_struct(
    strategy: impl StructStrategy,
    vis: &Visibility,
    name: &Ident,
    generics: &Generics,
    data_struct: &DataStruct,
) -> syn::Result<TokenStream> {
    let krate = stride_index_crate();
    let container = ContainerFields::from_syn(&data_struct.fields);
    let gen_ctx = strategy.generics_context(generics);
    let (view_name, spec_name) = (format_ident!("{}View", name), format_ident!("{}Spec", name));

    if container.is_unit() {
        return Ok(strategy.unit_struct_impl(vis, name, &gen_ctx));
    }

    let seq = FieldSequence::new(&container);
    let mappings: Vec<FieldMapping> = seq
        .fields
        .iter()
        .enumerate()
        .map(|(i, f)| strategy.map_field(vis, f, i))
        .collect();

    let spec_fields: Vec<_> = mappings
        .iter()
        .filter_map(|m| m.spec_field_def.clone())
        .chain(strategy.phantom_spec_field(vis, &gen_ctx, container.is_named()))
        .collect();
    let view_fields: Vec<_> = mappings
        .iter()
        .map(|m| m.view_field_def.clone())
        .chain(strategy.phantom_view_field(vis, &gen_ctx, container.is_named()))
        .collect();
    let from_item_inits: Vec<_> = mappings
        .iter()
        .map(|m| m.from_item_init.clone())
        .chain(strategy.phantom_to_view_init(&gen_ctx, container.is_named()))
        .collect();
    let item_inits: Vec<_> = mappings.iter().map(|m| m.item_init.clone()).collect();
    let spec_from_view_inits: Vec<_> = mappings
        .iter()
        .filter_map(|m| m.spec_from_view_init.clone())
        .collect();
    let decodes: Vec<_> = mappings
        .iter()
        .rev()
        .map(|m| m.decode_step.clone())
        .collect();
    let read_accs: Vec<_> = mappings.iter().map(|m| m.read_accessor.clone()).collect();
    let mut_accs: Vec<_> = mappings.iter().map(|m| m.mut_accessor.clone()).collect();

    let spec_block = strategy.spec_block(vis, name, &gen_ctx, &container, seq.fields, &spec_fields);
    let (view_gen_decl, view_gen_use, view_where) =
        strategy.view_generics(seq.fields.len(), &gen_ctx);
    let view_def =
        container.emit_struct_def(vis, &view_name, &view_gen_decl, &view_where, &view_fields);
    let view_boilerplate = emit_view_boilerplate(
        &view_name,
        &view_gen_decl,
        &view_gen_use,
        &view_where,
        &emit_struct_debug(&view_name, &container, seq.fields),
        &emit_struct_partial_eq(&container, seq.fields),
    );

    let radix = seq.view_radix(&read_accs, &mut_accs);
    let field_data: Vec<_> = seq
        .fields
        .iter()
        .zip(&mappings)
        .map(|(f, m)| (&f.ty, f.self_access(), m.spec_accessor.clone()))
        .collect();
    let horner = generate_horner_fold(&field_data);

    let emit_data = StructEmissionData {
        view_name: &view_name,
        spec_name: &spec_name,
        index_expr: &horner.index_expr,
        cardinality_expr: &horner.cardinality_expr,
        decodes: &decodes,
        constructor: &container.self_constructor(),
    };

    let trait_impl = strategy.trait_impl(name, &gen_ctx, &container, seq.fields, &emit_data);
    let (dynamic_horner, dynamic_card_product, dynamic_set_stmts) =
        (radix.index_expr, radix.card_product_expr, radix.set_stmts);

    let ty_generics = &gen_ctx.ty_generics;
    let view_spec_ty = strategy.view_spec_type(&spec_name, &gen_ctx);
    let view_spec_body =
        strategy.view_spec_body(&spec_name, &gen_ctx, &container, &spec_from_view_inits);
    let from_item_inst = container.wrap_instantiation(&quote!(#view_name), &from_item_inits);
    let item_inst = container.wrap_instantiation(&quote!(#name), &item_inits);

    let trailing_impl = mappings.last().map(|last| {
        let last_ty = &last.view_field_ty;
        let last_read = &last.read_accessor;
        quote! {
            impl #view_gen_decl #krate::TrailingView for #view_name #view_gen_use #view_where {
                type Trailing = #last_ty;

                #[inline(always)]
                fn trailing(&self) -> &Self::Trailing {
                    #last_read
                }
            }
        }
    });

    Ok(quote! {
        #spec_block
        #view_def
        #view_boilerplate

        impl #view_gen_decl #krate::StrideView for #view_name #view_gen_use #view_where {
            type Item = #name #ty_generics;
            type Spec = #view_spec_ty;

            #[inline(always)]
            #[allow(unused_variables)]
            fn from_item(item: &Self::Item, spec: Self::Spec) -> Self {
                #from_item_inst
            }

            #[inline(always)]
            fn from_index(index: ::core::primitive::usize, spec: Self::Spec) -> Self {
                Self::from_item(
                    &<#name #ty_generics as #krate::DynStrideIndex>::from_index_with(index, &spec),
                    spec,
                )
            }

            #[inline(always)]
            fn spec(&self) -> Self::Spec {
                #view_spec_body
            }

            #[inline(always)]
            fn index(&self) -> ::core::primitive::usize {
                #dynamic_horner
            }

            #[inline(always)]
            fn range(&self) -> ::core::ops::Range<::core::primitive::usize> {
                0..(#dynamic_card_product)
            }

            #[inline(always)]
            fn set(&mut self, val: ::core::primitive::usize) {
                ::core::debug_assert!(
                    val < #krate::StrideView::size(self),
                    "StrideView::set: index {} out of bounds for cardinality {}",
                    val,
                    #krate::StrideView::size(self)
                );
                let mut state = val;
                #dynamic_set_stmts
            }

            #[inline(always)]
            fn item(&self) -> Self::Item {
                #item_inst
            }
        }

        #trailing_impl
        #trait_impl
    })
}
