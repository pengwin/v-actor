//! Placement of virtual actors on shards through a directory, with migration.
//!
//! [`ShardedDirectory`] keeps one directory entry per actor id, the state machine
//! `v_verified_core::directory::DirectoryEntry`, and executes what it decides on a set of
//! single-threaded executors, the shards. The entry places a new instance, routes to the one
//! instance it tracks, and moves an instance to another shard by stopping it gracefully and
//! starting the next one only after the first is gone. Lean proves for the model of this
//! driver, `DeliverySystem`, that an id never has two instances and that the messages of one
//! sender are handled exactly once and in the order they were sent, across any migrations.
//!
//! [`DirectoryAddress`] sends through the directory: a message the old instance does not take
//! any more goes back to the sender, which waits until that instance is gone and sends it
//! again.

mod address;
mod entry;
mod error;
mod sharded;

pub use address::DirectoryAddress;
pub use error::DirectoryError;
pub use sharded::{Placement, ShardedDirectory};
