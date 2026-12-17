//! Crate-wide defaults: the async runtime in use and the crate version.

mod default_runtime;
mod version;

pub use default_runtime::DefaultRuntime;
pub use version::VERSION;
