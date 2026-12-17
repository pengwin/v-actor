//! Responder that returns a message result to its sender.

mod error;
mod responder_impl;

pub use error::ResponderError;
pub use responder_impl::*;
