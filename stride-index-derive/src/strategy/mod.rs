use proc_macro2::TokenStream;
use syn::{Generics, Ident, Visibility};

use crate::codegen::EnumDeriveCollector;
use crate::model::{ContainerFields, FieldBinding, GenericsContext};

pub mod dynamic_impl;
pub mod static_impl;

pub use dynamic_impl::DynamicStrategy;
pub use static_impl::StaticStrategy;

pub struct FieldMapping {
    pub spec_field_def: Option<TokenStream>,
    pub cursor_field_ty: TokenStream,
    pub cursor_field_def: TokenStream,
    pub from_item_init: TokenStream,
    pub item_init: TokenStream,
    pub spec_from_cursor_init: Option<TokenStream>,
    pub decode_step: TokenStream,
    pub read_accessor: TokenStream,
    pub mut_accessor: TokenStream,
    pub spec_accessor: Option<TokenStream>,
}

pub struct StructEmissionData<'a> {
    pub cursor_name: &'a Ident,
    pub spec_name: &'a Ident,
    pub index_expr: &'a TokenStream,
    pub cardinality_expr: &'a TokenStream,
    pub decodes: &'a [TokenStream],
    pub constructor: &'a TokenStream,
}

pub trait StructStrategy {
    fn generics_context<'a>(&self, generics: &'a Generics) -> GenericsContext<'a>;
    fn map_field(&self, vis: &Visibility, f: &FieldBinding, index: usize) -> FieldMapping;
    fn spec_block(
        &self,
        vis: &Visibility,
        name: &Ident,
        gen_ctx: &GenericsContext,
        container: &ContainerFields,
        fields: &[FieldBinding],
        spec_fields: &[TokenStream],
    ) -> Option<TokenStream>;
    fn cursor_generics(
        &self,
        field_count: usize,
        gen_ctx: &GenericsContext,
    ) -> (TokenStream, TokenStream, Option<TokenStream>);
    fn cursor_spec_type(&self, spec_name: &Ident, gen_ctx: &GenericsContext) -> TokenStream;
    fn cursor_spec_body(
        &self,
        spec_name: &Ident,
        gen_ctx: &GenericsContext,
        container: &ContainerFields,
        spec_from_cursor_inits: &[TokenStream],
    ) -> TokenStream;
    fn trait_impl(
        &self,
        name: &Ident,
        gen_ctx: &GenericsContext,
        container: &ContainerFields,
        fields: &[FieldBinding],
        data: &StructEmissionData,
    ) -> TokenStream;
    fn unit_struct_impl(
        &self,
        vis: &Visibility,
        name: &Ident,
        gen_ctx: &GenericsContext,
    ) -> TokenStream;
    fn phantom_spec_field(
        &self,
        vis: &Visibility,
        gen_ctx: &GenericsContext,
        is_named: bool,
    ) -> Option<TokenStream>;
    fn phantom_cursor_field(
        &self,
        vis: &Visibility,
        gen_ctx: &GenericsContext,
        is_named: bool,
    ) -> Option<TokenStream>;
    fn phantom_to_cursor_init(
        &self,
        gen_ctx: &GenericsContext,
        is_named: bool,
    ) -> Option<TokenStream>;
}

pub trait EnumStrategy {
    fn generics_context<'a>(&self, generics: &'a Generics) -> GenericsContext<'a>;
    fn push_unit_variant(
        &self,
        col: &mut EnumDeriveCollector,
        name: &Ident,
        cursor_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        gen_ctx: &GenericsContext,
    );
    fn push_composite_variant(
        &self,
        col: &mut EnumDeriveCollector,
        vis: &Visibility,
        name: &Ident,
        cursor_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        gen_ctx: &GenericsContext,
    );
    fn spec_block(
        &self,
        col: &EnumDeriveCollector,
        vis: &Visibility,
        name: &Ident,
        gen_ctx: &GenericsContext,
    ) -> Option<TokenStream>;
    fn cursor_stride_impl(
        &self,
        col: &EnumDeriveCollector,
        name: &Ident,
        cursor_name: &Ident,
        gen_ctx: &GenericsContext,
        total_cardinality: &TokenStream,
    ) -> TokenStream;
    fn trait_impl(
        &self,
        col: &EnumDeriveCollector,
        name: &Ident,
        gen_ctx: &GenericsContext,
        total_cardinality: &TokenStream,
    ) -> TokenStream;
}
