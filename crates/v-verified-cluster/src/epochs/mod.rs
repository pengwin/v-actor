//! Directory entry of one virtual actor id across membership epochs, where nodes fail, restart,
//! join and leave.
//!
//! Consensus commits membership epochs; every epoch names the owner node of the partition of
//! the id. An owner of a new epoch knows nothing of the entry: it rebuilds it from what the live
//! hosts answer, and serves only after that. A host that answered refuses activations sent by
//! owners of earlier epochs, so nothing the previous owner sent can create an instance once the
//! new owner serves. `EpochSystem` puts the epoch, the entry, the latest instance, the latest
//! activation and the messages between owner and hosts together, and states what it exists for:
//! an id never has two instances, and requests and stops go only to the instance the entry
//! tracks, whatever happens to membership.

mod host;
mod lame;
mod model;
mod system;
#[cfg(test)]
mod system_tests;

pub use model::*;
