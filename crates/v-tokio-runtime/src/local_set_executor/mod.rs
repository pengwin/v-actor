//! Local task set executor backed by a `tokio` `LocalSet`.

mod tokio_local_set;

pub use tokio_local_set::*;
