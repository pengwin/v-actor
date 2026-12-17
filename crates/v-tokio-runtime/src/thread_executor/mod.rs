//! Thread executor that runs a `tokio` runtime on a dedicated thread.

mod tokio_thread;

pub use tokio_thread::*;
