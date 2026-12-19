//! The peer actor: the life of the connection from the local node to one other node.

mod actor;
mod backoff;
#[cfg(test)]
mod backoff_tests;
mod factory;
mod messages;
mod virtual_actor;

pub use actor::PeerActor;
pub use backoff::{BACKOFF_FIRST, BACKOFF_MAX, INCOMPATIBLE_RETRY, backoff};
pub use factory::PeerActorFactory;
pub use messages::{Connect, ConnectionLost, GetPeerStatus, PeerConnection, Reconnect};
pub use virtual_actor::PeerVirtualActor;
