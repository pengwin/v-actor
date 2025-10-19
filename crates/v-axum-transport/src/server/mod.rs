//! Server side based on axum

mod handler;
mod models;
mod state;
mod transport;

// re-export
pub use models::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse};
pub use state::TransportState;

/// Utility functions for the axum transport layer
pub mod utils {
    pub use crate::utils::{actor_dispatch_uri, actor_send_uri};
}

pub use crate::server::transport::AxumServerTransport;

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterExt {
    /// Converts the axum router into an [`AxumServerTransport`].
    #[must_use]
    fn into_axum_transport(self, address: &str) -> AxumServerTransport;
}

impl VTransportRouterExt for axum::Router<TransportState> {
    fn into_axum_transport(self, address: &str) -> AxumServerTransport {
        AxumServerTransport::new(address, self)
    }
}
