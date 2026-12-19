//! Actor that writes every message it handles into a journal shared by all its instances.

mod actor;
mod journal;
mod messages;
mod virtual_actor;

pub use actor::JournalActorFactory;
pub use journal::Journal;
pub use messages::{AppendMessage, ThreadNameMessage};
pub use virtual_actor::JournalVirtualActor;
