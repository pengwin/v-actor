//! Message envelope traits and the default envelope.

mod default_envelope;
mod envelope_trait;
mod from_message_trait;
mod handle_by_trait;

pub use default_envelope::DefaultEnvelope;
pub use envelope_trait::{EnvelopeTuple, MessageEnvelope};
pub use from_message_trait::FromMessage;
pub use handle_by_trait::HandleBy;
