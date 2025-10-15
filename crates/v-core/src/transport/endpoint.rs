use serde::{Deserialize, Serialize};

/// Transport endpoint
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransportEndpoint {
    /// Transport name
    pub name: String,
    /// Endpoint string
    pub endpoint: String,
}

impl From<(&str, &str)> for TransportEndpoint {
    fn from((name, endpoint): (&str, &str)) -> Self {
        Self {
            name: name.to_string(),
            endpoint: endpoint.to_string(),
        }
    }
}
