//! Directory entry of one virtual actor id whose owner and host are different nodes.
//!
//! In a static cluster every id has one owner node, picked by the hash of the id, and its
//! instance runs on any shard of any node. Owner and hosts talk over the network: a message
//! can be late, lost or come twice, so the owner resends `Activate` until it hears back, and
//! hosts resend `Activated` and `Released` until the owner acknowledges them. A host creates
//! an instance only for a generation of the id it has not seen. `RemoteSystem` puts the
//! entry, its latest instance and every message between them together and states what it
//! exists for: an id never has two instances, and requests and stops go only to the instance
//! the entry tracks.

pub mod epoch;
mod model;
mod system;
#[cfg(test)]
mod system_tests;

pub use model::*;
