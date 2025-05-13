//! Actor runtime implementation which uses `tokio` as async runtime.

#![allow(clippy::future_not_send)]

mod cancellation_token;
mod local_set_executor;
mod mpsc_channel;
mod notify;
mod once_cell_async;
mod oneshot_channel;
mod runtime_impl;
mod thread_executor;

pub use runtime_impl::TokioRuntime;
