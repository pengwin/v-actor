use crate::utils::name_type;

name_type!(ExecutorName);

/// Creates a `const` [`ExecutorName`] from a string literal.
#[macro_export]
macro_rules! executor_name_literal {
    ($text:expr $(,)?) => {{ $crate::executor::ExecutorName($crate::utils::acr_str_literal!($text)) }};
}

pub use executor_name_literal as name_literal;
