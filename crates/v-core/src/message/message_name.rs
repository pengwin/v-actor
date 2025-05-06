/// Type for message names.
use arcstr::ArcStr;
use serde::{Deserialize, Serialize};

/// Creates a `const` [`ActorName`] from a string literal.
#[macro_export]
macro_rules! message_name_literal {
    ($text:expr $(,)?) => {{
        $crate::message::MessageName($crate::utils::acr_str_literal!($text))
    }};
}

pub use message_name_literal as name_literal;

/// Type for `MessageName`.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MessageName(pub ArcStr);

impl MessageName {
    /// Creates a new `MessageName`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(ArcStr::from(name))
    }
}

impl std::fmt::Debug for MessageName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MessageName({})", self.0)
    }
}

impl std::fmt::Display for MessageName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for MessageName {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for MessageName {
    fn from(name: String) -> Self {
        Self::new(&name)
    }
}
