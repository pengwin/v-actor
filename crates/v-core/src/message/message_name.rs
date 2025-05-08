use crate::utils::name_type;

name_type!(MessageName);

/// Creates a `const` [`MessageName`] from a string literal.
#[macro_export]
macro_rules! message_name_literal {
    ($text:expr $(,)?) => {{ $crate::message::MessageName($crate::utils::acr_str_literal!($text)) }};
}

pub use message_name_literal as name_literal;
