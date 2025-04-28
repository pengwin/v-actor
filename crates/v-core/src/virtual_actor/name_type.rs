use arcstr::ArcStr;
use serde::{Deserialize, Serialize};

/// Type for `ActorName`.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActorName(pub ArcStr);

impl ActorName {
    /// Creates a new `ActorName`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(ArcStr::from(name))
    }
}

impl std::fmt::Debug for ActorName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ActorName({})", self.0)
    }
}

impl std::fmt::Display for ActorName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for ActorName {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for ActorName {
    fn from(name: String) -> Self {
        Self::new(&name)
    }
}
