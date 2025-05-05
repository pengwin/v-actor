//! Abstractions for transport layer

mod registry;
mod remote_addr;
mod client_transport;

pub use registry::TransportRegistry;
pub use remote_addr::RemoteActorAddr;
pub use client_transport::ClientTransport;
pub(crate) use registry::MarkerTransportRegistry;
