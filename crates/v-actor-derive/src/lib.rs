//! This crate provides derive macros for the `v-actor` library.

// Proc macro entry points must be declared in the crate root, so this file cannot be
// declaration-only. The lint is reported for the whole crate, so an allow on the three
// functions has no effect; the functions only delegate to the `impl_*` modules.
#![cfg_attr(dylint_lib = "rust_layout", allow(layout_root_file_logic))]

mod impl_actor;
mod impl_message;
mod impl_virtual_actor;
mod utils;

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

/// Derive macro for [`VirtualActor`] trait.
#[proc_macro_derive(VirtualActor, attributes(message, remote_message, id, v_core))]
pub fn derive_actor(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    if let syn::Data::Struct(ref data) = input.data {
        impl_virtual_actor::impl_trait(&input.ident, data, &input.attrs)
    } else {
        TokenStream::from(
            syn::Error::new(input.ident.span(), "Only structs can derive `VirtualActor`")
                .to_compile_error(),
        )
    }
}

/// Derive macro for [`Actor`] trait.
#[proc_macro_derive(Actor, attributes(message, virtual_actor, id, v_core))]
pub fn derive_local_actor(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    if let syn::Data::Struct(ref data) = input.data {
        impl_actor::impl_trait(&input.ident, data, &input.attrs)
    } else {
        TokenStream::from(
            syn::Error::new(input.ident.span(), "Only structs can derive `Actor`")
                .to_compile_error(),
        )
    }
}

/// Derive macro for [`Message`] trait.
#[proc_macro_derive(Message, attributes(result, v_core))]
pub fn derive_message(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    if let syn::Data::Struct(_) = input.data {
        impl_message::impl_trait(&input.ident, &input.attrs)
    } else {
        TokenStream::from(
            syn::Error::new(input.ident.span(), "Only structs can derive `Message`")
                .to_compile_error(),
        )
    }
}
