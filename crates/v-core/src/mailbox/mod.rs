//! Mailbox module
//!
//! This module provides the mailbox implementation for the `v-actor` framework.

mod errors;
mod mailbox_rx;
mod mailbox_tx;
mod new_mailbox;

pub use errors::{ActorStoppedReasons, MailboxSenderError};
pub use mailbox_rx::MailboxRx;
pub use mailbox_tx::MailboxTx;
pub use new_mailbox::*;
