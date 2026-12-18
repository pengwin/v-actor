//! Directory entry of one virtual actor id: where its instance lives, and how it moves.
//!
//! The entry is owned by one directory shard and changes only there, one event at a time.
//! `DirectoryEntry` places a new instance on the shard it is told, routes requests to the
//! instance, and migrates an instance by stopping it and activating the next one on another
//! shard only once the old one is released. `DirectorySystem` pairs the entry with the hosted
//! instance and the messages between them, and states what the entry exists for: an id never
//! has two instances, and a request goes only to the instance the entry tracks.
//! `DeliverySystem` adds the mailbox of the instance and a sender that retries: across
//! migrations no message is lost, none is handled twice, and they are handled in the order
//! they were sent.

mod delivery;
#[cfg(test)]
mod delivery_tests;
mod entry;
#[cfg(test)]
mod entry_tests;
mod system;
#[cfg(test)]
mod system_tests;

pub use delivery::*;
pub use entry::*;
pub use system::*;
