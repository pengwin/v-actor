//! Contains primitives for runtime

mod config;
mod inner;
mod runtime_handle;
mod weak;

pub use config::RuntimeConfig;
pub use inner::{RuntimeShutdownError, RuntimeShutdownResult};
pub use runtime_handle::*;
pub use weak::RuntimeRef;
