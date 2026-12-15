use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, Type};

use crate::model::{ContainerFields, FieldBinding, GenericsContext, stride_index_crate};

pub struct FieldSequence<'a> {
    pub fields: &'a [FieldBinding],
}

impl<'a> FieldSequence<'a> {
    pub fn new(container: &'a ContainerFields) -> Self {
        Self {
            fields: container.bindings(),
        }
    }

    pub fn cursor_radix(
        &self,
        read_accs: &[TokenStream],
        mut_accs: &[TokenStream],
    ) -> CursorRadixResult {
        generate_cursor_mixed_radix(read_accs, mut_accs)
    }
}

#[derive(Default)]
pub struct EnumDeriveCollector {
    pub spec_struct_fields: Vec<TokenStream>,
    pub spec_bound_types: Vec<TokenStream>,
    pub sub_spec_struct_defs: Vec<TokenStream>,
    pub cursor_variants: Vec<TokenStream>,
    pub cursor_index_arms: Vec<TokenStream>,
    pub cursor_range_arms: Vec<TokenStream>,
    pub cursor_spec_arms: Vec<TokenStream>,
    pub to_cursor_arms: Vec<TokenStream>,
    pub from_cursor_arms: Vec<TokenStream>,
    pub cursor_debug_arms: Vec<TokenStream>,
    pub cursor_eq_arms: Vec<TokenStream>,
    pub index_arms: Vec<TokenStream>,
    pub cardinality_terms: Vec<TokenStream>,
    pub from_index_branches: Vec<TokenStream>,
    pub previous_cards: Vec<TokenStream>,
}

impl EnumDeriveCollector {
    pub fn current_offset(&self) -> TokenStream {
        let prev = &self.previous_cards;
        if prev.is_empty() {
            quote! { 0usize }
        } else {
            quote! { 0usize #(.checked_add(#prev).expect("StrideIndex: Variant offset overflowed usize capacity"))* }
        }
    }

    pub fn push_unit_variant(
        &mut self,
        name: &Ident,
        cursor_name: &Ident,
        var_ident: &Ident,
        container: &ContainerFields,
        gen_ctx: &GenericsContext,
        is_dynamic: bool,
    ) {
        let krate = stride_index_crate();
        let offset = self.current_offset();
        let val_pat = container.wrap_destructure(&quote!(#name::#var_ident));

        self.index_arms.push(quote! { #val_pat => #offset });
        self.cardinality_terms.push(quote! { 1usize });

        if is_dynamic {
            let spec_name = format_ident!("{}Spec", name);
            let ty_generics = &gen_ctx.ty_generics;
            self.cursor_variants.push(quote! {
                #var_ident {
                    __offset: ::core::primitive::usize,
                    __total: ::core::primitive::usize,
                    __spec: #spec_name #ty_generics,
                }
            });
            self.to_cursor_arms.push(quote! {
                #val_pat => #cursor_name::#var_ident {
                    __offset: #offset,
                    __total: <#name #ty_generics as #krate::DynStrideIndex>::cardinality(spec),
                    __spec: *spec,
                }
            });
            self.from_cursor_arms
                .push(quote! { #cursor_name::#var_ident { .. } => #name::#var_ident });
            self.cursor_index_arms
                .push(quote! { #cursor_name::#var_ident { __offset, .. } => *__offset });
            self.cursor_range_arms
                .push(quote! { #cursor_name::#var_ident { __total, .. } => 0..*__total });
            self.cursor_spec_arms
                .push(quote! { #cursor_name::#var_ident { __spec, .. } => *__spec });
        } else {
            let c_def = container.wrap_variant_definition(&[]);
            self.cursor_variants.push(quote! { #var_ident #c_def });
            self.to_cursor_arms
                .push(quote! { #val_pat => #cursor_name::#var_ident });
            self.from_cursor_arms
                .push(quote! { #cursor_name::#var_ident => #name::#var_ident });
            self.cursor_index_arms
                .push(quote! { #cursor_name::#var_ident => #offset });
        }

        self.cursor_debug_arms.push(emit_variant_debug_arm(
            cursor_name,
            var_ident,
            container,
            &[],
            is_dynamic,
        ));
        self.cursor_eq_arms.push(emit_variant_eq_arm(
            cursor_name,
            var_ident,
            container,
            &[],
            is_dynamic,
        ));

        self.from_index_branches.push(quote! {
            let card = 1usize;
            if state < card {
                return #name::#var_ident;
            }
            state -= card;
        });

        self.previous_cards.push(quote! { 1usize });
    }
}

pub struct HornerResult {
    pub index_expr: TokenStream,
    pub cardinality_expr: TokenStream,
}

pub struct CursorRadixResult {
    pub index_expr: TokenStream,
    pub card_product_expr: TokenStream,
    pub set_stmts: TokenStream,
}

pub fn field_terms(
    ty: &Type,
    val_expr: &TokenStream,
    spec_expr: Option<&TokenStream>,
) -> (TokenStream, TokenStream) {
    let krate = stride_index_crate();
    match spec_expr {
        None => {
            let index = quote! { #krate::StrideIndex::index(#val_expr) };
            let card = quote! { <#ty as #krate::StrideIndex>::CARDINALITY };
            (index, card)
        }
        Some(spec) => {
            let index = quote! { #krate::DynStrideIndex::index_with(#val_expr, #spec) };
            let card = quote! { <#ty as #krate::DynStrideIndex>::cardinality(#spec) };
            (index, card)
        }
    }
}

pub fn generate_horner_fold(fields: &[(&Type, TokenStream, Option<TokenStream>)]) -> HornerResult {
    if fields.is_empty() {
        return HornerResult {
            index_expr: quote! { 0usize },
            cardinality_expr: quote! { 1usize },
        };
    }

    let mut iter = fields.iter();
    let (first_ty, first_val, first_spec) = iter.next().unwrap();
    let (mut index_expr, mut cardinality_expr) =
        field_terms(first_ty, first_val, first_spec.as_ref());

    for (ty, val_expr, spec_expr) in iter {
        let (index, card) = field_terms(ty, val_expr, spec_expr.as_ref());
        index_expr = quote! {
            (#index_expr)
                .checked_mul(#card)
                .expect("StrideIndex: Horner fold index overflow")
                .checked_add(#index)
                .expect("StrideIndex: Horner fold index overflow")
        };

        cardinality_expr = match spec_expr {
            None => quote! {
                (#cardinality_expr)
                    .checked_mul(#card)
                    .expect("StrideIndex: State-space cardinality overflowed usize capacity")
            },
            Some(_) => quote! {
                (#cardinality_expr)
                    .checked_mul(#card)
                    .expect("DynStrideIndex: State-space cardinality overflowed usize capacity")
            },
        };
    }

    HornerResult {
        index_expr,
        cardinality_expr,
    }
}

pub fn generate_static_cursor_horner_fold(
    field_types: &[&Type],
    val_exprs: &[TokenStream],
) -> TokenStream {
    let krate = stride_index_crate();
    if field_types.is_empty() {
        return quote! { 0usize };
    }

    let mut iter = field_types.iter().zip(val_exprs.iter());
    let (&_first_ty, first_val) = iter.next().unwrap();
    let mut index_expr = quote! { #first_val };

    for (&ty, val_expr) in iter {
        let card = quote! { <#ty as #krate::StrideIndex>::CARDINALITY };
        index_expr = quote! {
            (#index_expr)
                .checked_mul(#card)
                .expect("StrideCursor: Horner fold index overflow")
                .checked_add(#val_expr)
                .expect("StrideCursor: Horner fold index overflow")
        };
    }
    index_expr
}

pub fn generate_cursor_mixed_radix(
    read_accessors: &[TokenStream],
    mut_accessors: &[TokenStream],
) -> CursorRadixResult {
    let krate = stride_index_crate();
    let mut dynamic_horner = quote! { 0usize };
    let mut dynamic_card_product = quote! { 1usize };

    for acc in read_accessors {
        dynamic_horner = quote! {
            (#dynamic_horner)
                .checked_mul(#krate::StrideCursor::size(#acc))
                .expect("StrideCursor: Mixed radix index overflow")
                .checked_add(#krate::StrideCursor::index(#acc))
                .expect("StrideCursor: Mixed radix index overflow")
        };
        dynamic_card_product = quote! {
            (#dynamic_card_product)
                .checked_mul(#krate::StrideCursor::size(#acc))
                .expect("StrideCursor: Mixed radix cardinality overflow")
        };
    }

    let rev_mut: Vec<_> = mut_accessors.iter().rev().collect();
    let set_stmts = quote! {
        #(
            let field_size = #krate::StrideCursor::size(#rev_mut);
            if field_size > 0 {
                #krate::StrideCursor::set(#rev_mut, state % field_size);
                state /= field_size;
            }
        )*
    };

    CursorRadixResult {
        index_expr: dynamic_horner,
        card_product_expr: dynamic_card_product,
        set_stmts,
    }
}

pub fn field_decode_step(
    _ty: &Type,
    ident: &Ident,
    spec_expr: Option<&TokenStream>,
) -> TokenStream {
    let krate = stride_index_crate();
    match spec_expr {
        None => quote! {
            let #ident = #krate::helpers::static_decode_step(&mut state);
        },
        Some(spec) => quote! {
            let #ident = #krate::helpers::dynamic_decode_step(&mut state, #spec);
        },
    }
}

pub fn to_snake_case(s: &str) -> String {
    let mut result = String::new();
    let chars: Vec<char> = s.chars().collect();
    for i in 0..chars.len() {
        let c = chars[i];
        if c.is_uppercase() {
            if i != 0 {
                let prev = chars[i - 1];
                let next = chars.get(i + 1);
                if prev.is_lowercase() || (next.is_some() && next.unwrap().is_lowercase()) {
                    result.push('_');
                }
            }
            result.push(c.to_ascii_lowercase());
        } else {
            result.push(c);
        }
    }
    result
}

pub fn emit_cursor_boilerplate(
    cursor_name: &Ident,
    impl_generics: &TokenStream,
    ty_generics: &TokenStream,
    where_clause: &Option<TokenStream>,
    debug_body: &TokenStream,
    eq_body: &TokenStream,
) -> TokenStream {
    quote! {
        impl #impl_generics ::core::marker::Copy for #cursor_name #ty_generics #where_clause {}
        impl #impl_generics ::core::clone::Clone for #cursor_name #ty_generics #where_clause {
            #[inline(always)]
            fn clone(&self) -> Self {
                *self
            }
        }

        impl #impl_generics ::core::fmt::Debug for #cursor_name #ty_generics #where_clause {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #debug_body
            }
        }

        impl #impl_generics ::core::cmp::PartialEq for #cursor_name #ty_generics #where_clause {
            fn eq(&self, other: &Self) -> ::core::primitive::bool {
                #eq_body
            }
        }
    }
}

pub fn emit_variant_debug_arm(
    cursor_name: &Ident,
    var_ident: &Ident,
    container: &ContainerFields,
    fields: &[FieldBinding],
    is_dynamic: bool,
) -> TokenStream {
    let var_name_str = var_ident.to_string();
    if container.is_unit() {
        if is_dynamic {
            quote! { #cursor_name::#var_ident { .. } => f.write_str(#var_name_str) }
        } else {
            quote! { #cursor_name::#var_ident => f.write_str(#var_name_str) }
        }
    } else if container.is_named() {
        let orig_ids: Vec<_> = fields.iter().map(|f| f.ident.as_ref().unwrap()).collect();
        let val_ids: Vec<_> = fields.iter().map(|f| &f.val_id).collect();
        let debug_fields: Vec<_> = fields
            .iter()
            .map(|f| {
                let id_str = f.ident.as_ref().unwrap().to_string();
                let val_id = &f.val_id;
                quote! { .field(#id_str, #val_id) }
            })
            .collect();

        quote! {
            #cursor_name::#var_ident { #(#orig_ids: #val_ids),*, .. } => {
                f.debug_struct(#var_name_str)
                    #(#debug_fields)*
                    .finish()
            }
        }
    } else {
        let val_ids: Vec<_> = fields.iter().map(|f| &f.val_id).collect();
        let debug_fields: Vec<_> = val_ids.iter().map(|v| quote! { .field(#v) }).collect();

        if is_dynamic {
            quote! {
                #cursor_name::#var_ident ( #(#val_ids,)* _offset, _total, _spec ) => {
                    f.debug_tuple(#var_name_str)
                        #(#debug_fields)*
                        .finish()
                }
            }
        } else {
            quote! {
                #cursor_name::#var_ident ( #(#val_ids),* ) => {
                    f.debug_tuple(#var_name_str)
                        #(#debug_fields)*
                        .finish()
                }
            }
        }
    }
}

pub fn emit_variant_eq_arm(
    cursor_name: &Ident,
    var_ident: &Ident,
    container: &ContainerFields,
    fields: &[FieldBinding],
    is_dynamic: bool,
) -> TokenStream {
    if container.is_unit() {
        if is_dynamic {
            quote! { (#cursor_name::#var_ident { .. }, #cursor_name::#var_ident { .. }) => true }
        } else {
            quote! { (#cursor_name::#var_ident, #cursor_name::#var_ident) => true }
        }
    } else if container.is_named() {
        let orig_ids: Vec<_> = fields.iter().map(|f| f.ident.as_ref().unwrap()).collect();
        let eq_lhs: Vec<_> = fields
            .iter()
            .map(|f| format_ident!("{}_lhs", f.ident.as_ref().unwrap()))
            .collect();
        let eq_rhs: Vec<_> = fields
            .iter()
            .map(|f| format_ident!("{}_rhs", f.ident.as_ref().unwrap()))
            .collect();
        let comps: Vec<_> = eq_lhs
            .iter()
            .zip(&eq_rhs)
            .map(|(l, r)| quote! { #l == #r })
            .collect();

        quote! {
            (
                #cursor_name::#var_ident { #(#orig_ids: #eq_lhs),*, .. },
                #cursor_name::#var_ident { #(#orig_ids: #eq_rhs),*, .. }
            ) => true #(&& #comps)*
        }
    } else {
        let eq_lhs: Vec<_> = fields
            .iter()
            .map(|f| format_ident!("{}_lhs", f.val_id))
            .collect();
        let eq_rhs: Vec<_> = fields
            .iter()
            .map(|f| format_ident!("{}_rhs", f.val_id))
            .collect();
        let comps: Vec<_> = eq_lhs
            .iter()
            .zip(&eq_rhs)
            .map(|(l, r)| quote! { #l == #r })
            .collect();

        if is_dynamic {
            quote! {
                (
                    #cursor_name::#var_ident ( #(#eq_lhs,)* _l_offset, _l_total, _l_spec ),
                    #cursor_name::#var_ident ( #(#eq_rhs,)* _r_offset, _r_total, _r_spec )
                ) => true #(&& #comps)*
            }
        } else {
            quote! {
                (
                    #cursor_name::#var_ident ( #(#eq_lhs),* ),
                    #cursor_name::#var_ident ( #(#eq_rhs),* )
                ) => true #(&& #comps)*
            }
        }
    }
}

pub fn emit_struct_debug(
    struct_name: &Ident,
    container: &ContainerFields,
    fields: &[FieldBinding],
) -> TokenStream {
    let name_str = struct_name.to_string();
    if container.is_named() {
        let debug_fields: Vec<_> = fields
            .iter()
            .map(|f| {
                let id = f.ident.as_ref().unwrap();
                let id_str = id.to_string();
                quote! { .field(#id_str, &self.#id) }
            })
            .collect();
        quote! {
            f.debug_struct(#name_str)
                #(#debug_fields)*
                .finish()
        }
    } else {
        let debug_fields: Vec<_> = fields
            .iter()
            .map(|f| {
                let acc = f.accessor();
                quote! { .field(&self.#acc) }
            })
            .collect();
        quote! {
            f.debug_tuple(#name_str)
                #(#debug_fields)*
                .finish()
        }
    }
}

pub fn emit_struct_partial_eq(container: &ContainerFields, fields: &[FieldBinding]) -> TokenStream {
    if fields.is_empty() {
        quote! { true }
    } else if container.is_named() {
        let eq_fields: Vec<_> = fields
            .iter()
            .map(|f| {
                let id = f.ident.as_ref().unwrap();
                quote! { self.#id == other.#id }
            })
            .collect();
        quote! { true #(&& #eq_fields)* }
    } else {
        let eq_fields: Vec<_> = fields
            .iter()
            .map(|f| {
                let acc = f.accessor();
                quote! { self.#acc == other.#acc }
            })
            .collect();
        quote! { true #(&& #eq_fields)* }
    }
}

pub fn emit_struct_hash(fields: &[FieldBinding]) -> TokenStream {
    let hash_stmts: Vec<_> = fields
        .iter()
        .map(|f| {
            let acc = f.accessor();
            quote! { ::core::hash::Hash::hash(&self.#acc, state); }
        })
        .collect();
    quote! { #(#hash_stmts)* }
}
