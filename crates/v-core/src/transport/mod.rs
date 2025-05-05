//! Abstractions for transport layer

mod registry;
mod remote_addr;

pub use registry::TransportRegistry;
pub use remote_addr::RemoteActorAddr;
