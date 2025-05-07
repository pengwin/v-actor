use arcstr::ArcStr;
use serde::{Deserialize, Serialize};

/// Creates a `const` [`ExecutorName`] from a string literal.
#[macro_export]
macro_rules! executor_name_literal {
    ($text:expr $(,)?) => {{ $crate::executor::ExecutorName($crate::utils::acr_str_literal!($text)) }};
}

pub use executor_name_literal as name_literal;

use crate::virtual_actor::ActorId;

/// Type for `ExecutorName`.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExecutorName(pub ArcStr);

impl ExecutorName {
    /// Creates a new `ExecutorName`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(ArcStr::from(name))
    }
}

impl std::fmt::Debug for ExecutorName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ExecutorName({})", self.0)
    }
}

impl std::fmt::Display for ExecutorName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for ExecutorName {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for ExecutorName {
    fn from(name: String) -> Self {
        Self::new(&name)
    }
}

impl ActorId for ExecutorName {}
