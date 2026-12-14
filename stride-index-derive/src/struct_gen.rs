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
    let to_view_inits: Vec<_> = mappings
        .iter()
        .map(|m| m.to_view_init.clone())
        .chain(strategy.phantom_to_view_init(&gen_ctx, container.is_named()))
        .collect();
    let from_view_inits: Vec<_> = mappings.iter().map(|m| m.from_view_init.clone()).collect();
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
        to_view_inst: &container.wrap_instantiation(&quote!(#view_name), &to_view_inits),
        from_view_inst: &container.wrap_instantiation(&quote!(Self), &from_view_inits),
        decodes: &decodes,
        constructor: &container.self_constructor(),
    };

    let trait_impl = strategy.trait_impl(name, &gen_ctx, &container, seq.fields, &emit_data);
    let (dynamic_horner, dynamic_card_product, dynamic_set_stmts) =
        (radix.index_expr, radix.card_product_expr, radix.set_stmts);

    Ok(quote! {
        #spec_block
        #view_def
        #view_boilerplate

        impl #view_gen_decl #krate::StrideView for #view_name #view_gen_use #view_where {
            #[inline(always)] fn index(&self) -> ::core::primitive::usize { #dynamic_horner }
            #[inline(always)] fn range(&self) -> ::core::ops::Range<::core::primitive::usize> { 0..(#dynamic_card_product) }
            #[inline(always)] fn set_unchecked(&mut self, val: ::core::primitive::usize) {
                let mut state = val;
                #dynamic_set_stmts
            }
        }

        #trait_impl
    })
}
