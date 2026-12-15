use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Fields, Generics, Ident, Index, Type, Visibility};

pub fn stride_index_crate() -> TokenStream {
    match crate_name("stride-index") {
        Ok(FoundCrate::Itself) => quote!(::stride_index),
        Ok(FoundCrate::Name(name)) => {
            let ident = format_ident!("{}", name);
            quote!(::#ident)
        }
        Err(_) => quote!(::stride_index),
    }
}

#[cfg(feature = "serde")]
fn stride_index_serde_crate_str() -> String {
    match crate_name("stride-index") {
        Ok(FoundCrate::Itself) => "::stride_index::__serde".to_string(),
        Ok(FoundCrate::Name(name)) => format!("::{name}::__serde"),
        Err(_) => "::stride_index::__serde".to_string(),
    }
}

#[cfg(feature = "serde")]
pub fn serde_spec_attrs(is_generic: bool, bound_types: &[TokenStream]) -> TokenStream {
    let krate = stride_index_crate();
    let serde_crate = stride_index_serde_crate_str();
    if is_generic {
        let ser_bounds: Vec<String> = bound_types
            .iter()
            .map(|ty| format!("{ty}: {serde_crate}::Serialize"))
            .collect();
        let de_bounds: Vec<String> = bound_types
            .iter()
            .map(|ty| format!("{ty}: {serde_crate}::Deserialize<'de>"))
            .collect();
        let ser_bound = ser_bounds.join(", ");
        let de_bound = de_bounds.join(", ");
        quote! {
            #[derive(#krate::__serde::Serialize, #krate::__serde::Deserialize)]
            #[serde(
                crate = #serde_crate,
                bound(serialize = #ser_bound, deserialize = #de_bound)
            )]
        }
    } else {
        quote! {
            #[derive(#krate::__serde::Serialize, #krate::__serde::Deserialize)]
            #[serde(crate = #serde_crate)]
        }
    }
}

#[cfg(not(feature = "serde"))]
pub fn serde_spec_attrs(_is_generic: bool, _bound_types: &[TokenStream]) -> TokenStream {
    TokenStream::new()
}

pub struct FieldBinding {
    pub index: usize,
    pub ident: Option<Ident>,
    pub ty: Type,
    pub val_id: Ident,
}

impl FieldBinding {
    pub fn accessor(&self) -> TokenStream {
        match &self.ident {
            Some(id) => quote! { #id },
            None => {
                let idx = Index::from(self.index);
                quote! { #idx }
            }
        }
    }

    pub fn self_access(&self) -> TokenStream {
        let acc = self.accessor();
        quote! { &self.#acc }
    }

    pub fn def_token(&self, vis: &Visibility, ty_expr: TokenStream) -> TokenStream {
        match &self.ident {
            Some(id) => quote! { #vis #id: #ty_expr },
            None => quote! { #vis #ty_expr },
        }
    }

    pub fn init_token(&self, expr: TokenStream) -> TokenStream {
        match &self.ident {
            Some(id) => quote! { #id: #expr },
            None => quote! { #expr },
        }
    }

    pub fn pattern_token(&self) -> TokenStream {
        let val_id = &self.val_id;
        match &self.ident {
            Some(id) => quote! { #id: #val_id },
            None => quote! { #val_id },
        }
    }
}

pub enum ContainerFields {
    Named(Vec<FieldBinding>),
    Unnamed(Vec<FieldBinding>),
    Unit,
}

impl ContainerFields {
    pub fn from_syn(fields: &Fields) -> Self {
        match fields {
            Fields::Named(named) => {
                let bindings = named
                    .named
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        let id = f.ident.clone().unwrap();
                        let val_id = format_ident!("_val_{}", id);
                        FieldBinding {
                            index: i,
                            ident: Some(id),
                            ty: f.ty.clone(),
                            val_id,
                        }
                    })
                    .collect();
                ContainerFields::Named(bindings)
            }
            Fields::Unnamed(unnamed) => {
                let bindings = unnamed
                    .unnamed
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        let val_id = format_ident!("_val_{}", i);
                        FieldBinding {
                            index: i,
                            ident: None,
                            ty: f.ty.clone(),
                            val_id,
                        }
                    })
                    .collect();
                ContainerFields::Unnamed(bindings)
            }
            Fields::Unit => ContainerFields::Unit,
        }
    }

    pub fn bindings(&self) -> &[FieldBinding] {
        match self {
            ContainerFields::Named(b) | ContainerFields::Unnamed(b) => b,
            ContainerFields::Unit => &[],
        }
    }

    pub fn is_named(&self) -> bool {
        matches!(self, ContainerFields::Named(_))
    }

    pub fn is_unit(&self) -> bool {
        matches!(self, ContainerFields::Unit)
    }

    pub fn emit_struct_def(
        &self,
        vis: &Visibility,
        name: &Ident,
        struct_generics: &TokenStream,
        where_clause: &Option<TokenStream>,
        fields: &[TokenStream],
    ) -> TokenStream {
        match self {
            ContainerFields::Named(_) => quote! {
                #vis struct #name #struct_generics #where_clause {
                    #(#fields),*
                }
            },
            ContainerFields::Unnamed(_) => quote! {
                #vis struct #name #struct_generics ( #(#fields),* ) #where_clause;
            },
            ContainerFields::Unit => quote! {
                #vis struct #name #struct_generics #where_clause;
            },
        }
    }

    pub fn wrap_variant_definition(&self, fields: &[TokenStream]) -> TokenStream {
        match self {
            ContainerFields::Named(_) => quote! { { #(#fields),* } },
            ContainerFields::Unnamed(_) => quote! { ( #(#fields),* ) },
            ContainerFields::Unit => quote! {},
        }
    }

    pub fn wrap_instantiation(&self, prefix: &TokenStream, inits: &[TokenStream]) -> TokenStream {
        match self {
            ContainerFields::Named(_) => quote! { #prefix { #(#inits),* } },
            ContainerFields::Unnamed(_) => quote! { #prefix ( #(#inits),* ) },
            ContainerFields::Unit => quote! { #prefix },
        }
    }

    pub fn wrap_destructure(&self, prefix: &TokenStream) -> TokenStream {
        let pats: Vec<_> = self.bindings().iter().map(|f| f.pattern_token()).collect();
        match self {
            ContainerFields::Named(_) => quote! { #prefix { #(#pats),* } },
            ContainerFields::Unnamed(_) => quote! { #prefix ( #(#pats),* ) },
            ContainerFields::Unit => quote! { #prefix },
        }
    }

    pub fn self_constructor(&self) -> TokenStream {
        let inits: Vec<_> = self
            .bindings()
            .iter()
            .map(|f| {
                let val_id = &f.val_id;
                f.init_token(quote! { #val_id })
            })
            .collect();
        self.wrap_instantiation(&quote!(Self), &inits)
    }
}

pub struct GenericsContext<'a> {
    pub is_generic: bool,
    pub type_params: Vec<&'a Ident>,
    pub struct_generics: TokenStream,
    pub impl_generics: syn::ImplGenerics<'a>,
    pub ty_generics: syn::TypeGenerics<'a>,
    pub where_clause: Option<TokenStream>,
}

impl<'a> GenericsContext<'a> {
    pub fn from_syn(generics: &'a Generics, trait_name: &str) -> Self {
        let krate = stride_index_crate();
        let trait_ident = format_ident!("{}", trait_name);
        let trait_path = quote!(#krate::#trait_ident);

        let is_generic = !generics.params.is_empty();
        let generic_params = &generics.params;
        let struct_generics = if is_generic {
            quote! { <#generic_params> }
        } else {
            quote! {}
        };

        let type_params: Vec<&'a Ident> = generics.type_params().map(|tp| &tp.ident).collect();

        let mut generics_cloned = generics.clone();
        if is_generic {
            let where_clause = generics_cloned.make_where_clause();
            for tp in &type_params {
                where_clause
                    .predicates
                    .push(syn::parse_quote!(#tp: #trait_path));
            }
        }

        let (impl_generics, ty_generics, _) = generics.split_for_impl();
        let where_clause = if is_generic {
            let w = generics_cloned.where_clause.unwrap();
            Some(quote! { #w })
        } else {
            None
        };

        Self {
            is_generic,
            type_params,
            struct_generics,
            impl_generics,
            ty_generics,
            where_clause,
        }
    }

    pub fn phantom_def(&self, vis: &Visibility, is_named: bool) -> Option<TokenStream> {
        self.phantom_def_with_attrs(vis, is_named, TokenStream::new())
    }

    pub fn phantom_def_with_attrs(
        &self,
        vis: &Visibility,
        is_named: bool,
        attrs: TokenStream,
    ) -> Option<TokenStream> {
        if !self.is_generic {
            return None;
        }
        let types = &self.type_params;
        if is_named {
            Some(quote! { #attrs #vis _marker: ::core::marker::PhantomData<fn() -> (#(#types),*)> })
        } else {
            Some(quote! { #attrs #vis ::core::marker::PhantomData<fn() -> (#(#types),*)> })
        }
    }

    pub fn phantom_init(&self, is_named: bool) -> Option<TokenStream> {
        if !self.is_generic {
            return None;
        }
        if is_named {
            Some(quote! { _marker: ::core::marker::PhantomData })
        } else {
            Some(quote! { ::core::marker::PhantomData })
        }
    }
}
