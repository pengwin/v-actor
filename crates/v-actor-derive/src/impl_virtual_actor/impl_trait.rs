use quote::quote;
use syn::{Attribute, DataStruct, Ident, Type, spanned::Spanned};

use crate::utils::{get_messages_types, get_remote_messages_types, map_envelope_variant};

pub fn impl_trait(
    struct_ident: &Ident,
    data_struct: &DataStruct,
    attributes: &[Attribute],
) -> proc_macro::TokenStream {
    let name = &struct_ident;
    let messages_types = get_messages_types(attributes);
    let remote_messages_types = get_remote_messages_types(attributes);

    let (envelope_type_path, envelope) =
        construct_envelope(name, &messages_types, &remote_messages_types);

    let actor_id_type = get_actor_id_type(data_struct, attributes).unwrap_or_else(|| quote!(()));

    quote!(
            impl ::v_actor::prelude::VirtualActor for #name {
                type Id = #actor_id_type;

                fn name() -> ::v_actor::prelude::ActorName {
                    static ACTOR_NAME: ::v_actor::prelude::ActorName = ::v_actor::prelude::actor_name_literal!(stringify!(#struct_ident));
                    ACTOR_NAME.clone()
                }
                type Envelope = #envelope_type_path;
            }

            #envelope
    )
    .into()
}

fn construct_envelope(
    actor_name: &Ident,
    messages_types: &[Type],
    remote_messages_types: &[Type],
) -> (proc_macro2::TokenStream, proc_macro2::TokenStream) {
    if messages_types.is_empty() {
        return (quote!(::v_actor::prelude::DefaultEnvelope), quote!(()));
    }

    let envelope_name = format!("{actor_name}Envelope");
    let envelope_name_ident = syn::Ident::new(&envelope_name, actor_name.span());

    let envelope_mod_name = format!("v_actor__generated_{actor_name}Envelope");
    let envelope_mod_name_ident = syn::Ident::new(&envelope_mod_name, actor_name.span());
    (
        quote!(#envelope_mod_name_ident::#envelope_name_ident),
        envelope_with_messages(
            &envelope_name_ident,
            &envelope_mod_name_ident,
            messages_types,
            remote_messages_types,
        ),
    )
}

#[allow(clippy::too_many_lines)]
fn envelope_with_messages(
    envelope_name_ident: &Ident,
    envelope_mod_name_ident: &Ident,
    messages_types: &[Type],
    remote_messages_types: &[Type],
) -> proc_macro2::TokenStream {
    let variants = messages_types.iter().map(|message_type| {
        let (variant_name, message_type) = map_envelope_variant(message_type);
        quote!(#variant_name(::v_actor::prelude::MessageContext< #message_type>, Option<::v_actor::prelude::Responder< #message_type>>))
    });

    let message_name_match = messages_types.iter().map(|message_type| {
        let (variant_name, message_type) = map_envelope_variant(message_type);
        quote!(Self::#variant_name(_, _) => <#message_type as ::v_actor::message::Message>::name())
    });

    let supported_message = messages_types.iter().map(|message_type| {
        let (_, message_type) = map_envelope_variant(message_type);
        quote!(result.insert(<#message_type as ::v_actor::message::Message>::name()))
    });

    let request_contexts = messages_types.iter().map(|message_type| {
        let (variant_name, _) = map_envelope_variant(message_type);
        quote!(Self::#variant_name(msg, _) => &msg.request_context)
    });

    let from_message = messages_types.iter().map(|message_type| {
        let (variant_name, message_type) = map_envelope_variant(message_type);
        quote!(
            impl From<::v_actor::prelude::EnvelopeTuple< #message_type>> for #envelope_name_ident {
                fn from(value: ::v_actor::prelude::EnvelopeTuple< #message_type>) -> Self {
                    Self::#variant_name(value.0, value.1)
                }
            }

            impl TryInto<::v_actor::prelude::EnvelopeTuple< #message_type>> for #envelope_name_ident {
                type Error = Self;

                fn try_into(self) -> Result<::v_actor::prelude::EnvelopeTuple< #message_type>, Self::Error> {
                    match self {
                        Self::#variant_name(message, result) => Ok((message, result)),
                        _ => Err(self),
                    }
                }
            }
        )
    });

    let message_handlers_guards = messages_types.iter().map(|message_type| {
        let (_, message_type) = map_envelope_variant(message_type);
        quote!(::v_actor::prelude::MessageHandler< #message_type>)
    });

    let message_handlers = messages_types.iter().map(|message_type| {
        let (variant, _) = map_envelope_variant(message_type);
        quote!(Self::#variant(message, sender) => {
            actor.handle_with_response(message, sender, ctx).await
        })
    });

    let remote_registers = remote_messages_types.iter().map(|message_type| {
        let (_, message_type) = map_envelope_variant(message_type);
        quote!(mut_t = mut_t.register::<A, #message_type>())
    });

    let try_handle_by_remotes = remote_messages_types.iter().map(|message_type| {
        let (variant, message_type) = map_envelope_variant(message_type);
        quote!(Self::#variant(message, responder) => {
            Some(remote.send_tuple::<#message_type>((message, responder)).await)
        })
    });

    quote!(

        #[allow(non_snake_case)]
        mod #envelope_mod_name_ident {
            pub enum #envelope_name_ident {
                #(#variants,)*
            }

            impl ::v_actor::prelude::MessageEnvelope for #envelope_name_ident {
                fn message_name(&self) -> ::v_actor::prelude::MessageName {
                    match (self) {
                        #(#message_name_match,)*
                    }
                }

                fn supported_messages() -> ::std::collections::HashSet<::v_actor::message::MessageName> {
                    let mut result = ::std::collections::HashSet::new();
                    #(#supported_message;)*
                    result
                }

                fn request_context(&self) -> &::v_actor::prelude::RequestContext {
                    match (self) {
                        #(#request_contexts,)*
                    }
                }

                fn register_remotes<T, A>(t: T) -> T
                where
                    T: ::v_actor::prelude::TransportRegistry,
                    A: ::v_actor::prelude::VirtualActor<Envelope = Self>,
                {
                    let mut mut_t = t;
                    #(#remote_registers;)*
                    mut_t
                }

                #[allow(clippy::match_wildcard_for_single_variants)]
                async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ::v_actor::prelude::errors::ActorAddressError>>
                where
                    A: ::v_actor::prelude::VirtualActor<Envelope = Self>,
                    T: ::v_actor::prelude::RemoteActorAddr< A>,
                {
                    match self {
                        #(#try_handle_by_remotes,)*
                        _ => None,
                    }
                }
            }

            #(#from_message)*

            impl<LA> ::v_actor::prelude::HandleBy< LA> for #envelope_name_ident
            where
                LA: ::v_actor::prelude::Actor + #( #message_handlers_guards + )*,
                <LA as ::v_actor::prelude::Actor>::VirtualActor: ::v_actor::prelude::VirtualActor<Envelope = Self>,
            {
                async fn handle_by(self,
                    actor: &mut LA,
                    ctx: &::v_actor::prelude::ActorContext< LA::VirtualActor>,) -> Result<(), ::v_actor::prelude::errors::MessageProcessingError> {
                    use ::v_actor::prelude::MessageHandler;
                    use ::v_actor::prelude::Responder;
                    match self {
                        #(#message_handlers,)*
                    }
                }
            }
        }
    )
}

fn get_actor_id_type(
    data_struct: &DataStruct,
    attributes: &[Attribute],
) -> Option<proc_macro2::TokenStream> {
    let actor_id_from_fields = data_struct.fields.iter().find_map(|field| {
        if field.ident.as_ref().is_some_and(|ident| ident == "id") {
            Some(&field.ty)
        } else {
            None
        }
    });

    let actor_id_from_attrs = get_actor_id_type_from_attrs(attributes);

    match (actor_id_from_fields, actor_id_from_attrs) {
        (Some(actor_id_type), Some(_)) => Some(
            syn::Error::new(
                actor_id_type.span(),
                "Please use either field or attribute to specify actor id type",
            )
            .to_compile_error(),
        ),
        (Some(actor_id_type), None) => Some(quote!(#actor_id_type)),
        (None, Some(actor_id_type)) => Some(quote!(#actor_id_type)),
        (None, None) => None,
    }
}

fn get_actor_id_type_from_attrs(attributes: &[Attribute]) -> Option<Type> {
    attributes.iter().find_map(|attr| {
        if attr.path().is_ident("id") {
            attr.parse_args::<Type>().ok()
        } else {
            None
        }
    })
}
