use quote::quote;
use syn::{Attribute, DataStruct, Field, Ident, Type};

pub fn impl_trait(
    struct_ident: &Ident,
    data_struct: &DataStruct,
    attributes: &[Attribute],
) -> proc_macro::TokenStream {
    let name = &struct_ident;

    let actor_type = if let Some(actor_type) = get_actor_type(attributes) {
        quote!(#actor_type)
    } else {
        return syn::Error::new(
                struct_ident.span(),
                "Please use attribute `virtual_actor` to specify actor type.\nExample:\n\t#[derive(Actor)]\n\t#[virtual_actor(MyVirtualActor)]\n\tstruct MyActor;",
            )
            .to_compile_error().into();
    };

    let actor_id_type = get_actor_id_type(data_struct);

    let impl_actor_with_id = match actor_id_type {
        None => quote!(),
        Some((actor_id_type, actor_id_field)) => quote!(
            impl<R: ::v_actor::prelude::AsyncRuntime> ::v_actor::prelude::ActorWithId<R, #actor_id_type> for #name {
                fn id(&self) -> &#actor_id_type {
                    &self.#actor_id_field
                }
            }
        ),
    };

    quote!(
            impl<R: ::v_actor::prelude::AsyncRuntime> ::v_actor::prelude::Actor<R> for #name {
                type VirtualActor = #actor_type;

                fn name() -> ::v_actor::prelude::ActorName {
                    static ACTOR_NAME: ::v_actor::prelude::ActorName = ::v_actor::prelude::actor_name_literal!(stringify!(#struct_ident));
                    ACTOR_NAME.clone()
                }
            }

            #impl_actor_with_id
    )
    .into()
}

fn get_actor_type(attributes: &[Attribute]) -> Option<Type> {
    attributes.iter().find_map(|attr| {
        if attr.path().is_ident("virtual_actor") {
            attr.parse_args::<Type>().ok()
        } else {
            None
        }
    })
}

pub fn get_actor_id_type(
    data_struct: &DataStruct,
) -> Option<(proc_macro2::TokenStream, proc_macro2::TokenStream)> {
    let actor_id_field = data_struct.fields.iter().find_map(|field| {
        if field.ident.as_ref().map_or(false, |ident| ident == "id") {
            Some(field)
        } else {
            None
        }
    });

    let actor_id_field_with_attr = data_struct.fields.iter().find_map(|field| {
        if check_field_attributes(field) {
            Some(field)
        } else {
            None
        }
    });

    let actor_id_field = actor_id_field_with_attr.or(actor_id_field);

    match &actor_id_field {
        Some(actor_id_field) => match &actor_id_field.ident {
            Some(ident) => {
                let ty = &actor_id_field.ty;
                Some((quote!(#ty), quote!(#ident)))
            },
            None => None,
        },
        None => None,
    }
}

fn check_field_attributes(field: &Field) -> bool {
    field
        .attrs
        .iter()
        .find_map(|attr| {
            if attr.path().is_ident("id") {
                Some(true)
            } else {
                None
            }
        })
        .unwrap_or_default()
}
