use crate::utils::name_type;

name_type!(ActorName);

/// Creates a `const` [`ActorName`] from a string literal.
#[macro_export]
macro_rules! actor_name_literal {
    ($text:expr $(,)?) => {{ $crate::virtual_actor::ActorName($crate::utils::acr_str_literal!($text)) }};
}

pub use actor_name_literal as name_literal;
