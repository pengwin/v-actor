//! Bounded multi-producer channel backed by `tokio`.

mod tokio_mpsc;

pub use tokio_mpsc::*;
