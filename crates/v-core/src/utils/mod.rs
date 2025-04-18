//! Module contains various utility functions and types used throughout the library.

mod boxed_future;
mod error_with_data;
mod notifier;
mod panic_utils;
mod promise;

pub use boxed_future::{BoxedFuture, BoxedSendFuture};
pub use error_with_data::ErrWithData;
pub use notifier::Notifier;
pub use panic_utils::unwrap_panic_message;
pub use promise::*;
