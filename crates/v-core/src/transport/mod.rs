//! Abstractions for transport layer

mod client_transport;
mod registry;
mod remote_addr;
mod transport_error_trait;

pub use client_transport::ClientTransport;
pub(crate) use registry::MarkerTransportRegistry;
pub use registry::TransportRegistry;
pub use remote_addr::RemoteActorAddr;
pub use transport_error_trait::TransportErrorTrait;
