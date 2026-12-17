//! Abstraction of a oneshot channel.

mod channel_traits;
mod errors;

pub use channel_traits::*;
pub use errors::OneshotReceiverError;
pub use errors::OneshotSenderError;
