//! Abstractions for transport layer

mod client_transport;
mod endpoint;
mod registry;
mod remote_addr;
mod server_transport;
mod transport_error_trait;

pub use client_transport::ClientTransport;
pub use endpoint::TransportEndpoint;
pub(crate) use registry::MarkerTransportRegistry;
pub use registry::TransportRegistry;
pub use registry::TransportRegistryForActor;
pub use remote_addr::RemoteActorAddr;
pub use server_transport::{ServerTransport, ZeroServerTransport};
pub use transport_error_trait::TransportErrorTrait;
