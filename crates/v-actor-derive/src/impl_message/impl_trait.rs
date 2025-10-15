use quote::quote;
use syn::{Attribute, Ident};

pub fn impl_trait(struct_ident: &Ident, attributes: &[Attribute]) -> proc_macro::TokenStream {
    let name = &struct_ident;

    let result_type = extract_result_type(attributes);

    let prelude = crate::utils::resolve_prelude(attributes);

    quote!(
            impl #prelude::Message for #name {
                type Result = #result_type;
                fn name() -> #prelude::MessageName {
                    static MESSAGE_NAME: #prelude::MessageName = #prelude::message_name_literal!(stringify!(#struct_ident));
                    MESSAGE_NAME.clone()
                }
            }
    )
    .into()
}

fn extract_result_type(attributes: &[Attribute]) -> proc_macro2::TokenStream {
    let result_type = attributes.iter().find_map(|attr| {
        if attr.path().is_ident("result") {
            attr.parse_args::<syn::Type>().ok()
        } else {
            None
        }
    });

    result_type.map_or_else(|| quote!(()), |result_type| quote!(#result_type))
}
