use v_core::utils::name_type;

pub use v_core::utils::acr_str_literal;

name_type!(NodeName);

/// Creates a `const` [`NodeName`] from a string literal.
#[macro_export]
macro_rules! node_name_literal {
    ($text:expr $(,)?) => {{ $crate::NodeName($crate::acr_str_literal!($text)) }};
}

pub use node_name_literal as name_literal;
