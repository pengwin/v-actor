use quote::quote;
use syn::{Attribute, Ident, Type, spanned::Spanned};

pub fn get_messages_types(attributes: &[Attribute]) -> Vec<Type> {
    attributes
        .iter()
        .filter_map(|attr| {
            if attr.path().is_ident("message") || attr.path().is_ident("remote_message") {
                attr.parse_args::<syn::Type>().ok()
            } else {
                None
            }
        })
        .collect()
}

pub fn get_remote_messages_types(attributes: &[Attribute]) -> Vec<Type> {
    attributes
        .iter()
        .filter_map(|attr| {
            if attr.path().is_ident("remote_message") {
                attr.parse_args::<syn::Type>().ok()
            } else {
                None
            }
        })
        .collect()
}

pub fn map_envelope_variant(ty: &Type) -> (proc_macro2::TokenStream, proc_macro2::TokenStream) {
    match ty {
        Type::Path(type_path) => {
            if type_path.path.segments.len() == 1 {
                let ident = &type_path.path.segments[0].ident;
                let variant_ident = sanitize_type_name(ident);
                return (quote!(#variant_ident), quote!(super::#ty));
            }
            (quote!(), syn::Error::new(
                    ty.span(),
                    "Only simple type paths are supported for message attributes. Please import type into the scope with `use` statement",
                ).to_compile_error()
            )
        }
        _ => (
            quote!(),
            syn::Error::new(
                ty.span(),
                "Only simple type paths are supported for message attributes",
            )
            .to_compile_error(),
        ),
    }
}

fn sanitize_type_name(type_ident: &Ident) -> Ident {
    let str = format!("Message{type_ident}",).replace(['>', '<', '.', ':'], "_");
    Ident::new(&str, type_ident.span())
}

pub fn resolve_prelude(attributes: &[Attribute]) -> proc_macro2::TokenStream {
    let use_v_core = attributes.iter().any(|attr| attr.path().is_ident("v_core"));

    if use_v_core {
        prelude_ident_v_core()
    } else {
        prelude_ident_v_actor()
    }
}

fn prelude_ident_v_core() -> proc_macro2::TokenStream {
    quote::quote!(::v_core::prelude)
}

fn prelude_ident_v_actor() -> proc_macro2::TokenStream {
    quote::quote!(::v_actor::prelude)
}
