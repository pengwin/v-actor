use quote::quote;
use syn::{Attribute, DataStruct, Ident, Type};

pub fn impl_trait(
    struct_ident: &Ident,
    _data_struct: &DataStruct,
    attributes: &[Attribute],
) -> proc_macro::TokenStream {
    let name = &struct_ident;

    let actor_type = if let Some(actor_type) = get_actor_type(attributes) {
        quote!(#actor_type)
    } else {
        return syn::Error::new(
                struct_ident.span(),
                "Please use attribute `actor` to specify actor type.\nExample:\n\t#[derive(LocalActor)]\n\t#[actor(MyActor)]\n\tstruct MyLocalActor;",
            )
            .to_compile_error().into();
    };

    let actor_factory_type = get_actor_factory_type(attributes);

    quote!(
            impl<R: ::v_actor::prelude::AsyncRuntime> ::v_actor::local_actor::LocalActor<R> for #name {
                type Actor = #actor_type;
                type Factory = #actor_factory_type;

                fn name() -> ::v_actor::actor::ActorName {
                    stringify!(#struct_ident)
                }
            }
    )
    .into()
}

fn get_actor_type(attributes: &[Attribute]) -> Option<Type> {
    attributes.iter().find_map(|attr| {
        if attr.path().is_ident("actor") {
            attr.parse_args::<Type>().ok()
        } else {
            None
        }
    })
}

fn get_actor_factory_type(attributes: &[Attribute]) -> proc_macro2::TokenStream {
    match attributes.iter().find_map(|attr| {
        if attr.path().is_ident("factory") {
            attr.parse_args::<Type>().ok()
        } else {
            None
        }
    }) {
        Some(factory_type) => quote!(#factory_type),
        None => quote!(::v_actor::local_actor::DefaultActorFactory<R, Self>),
    }
}
