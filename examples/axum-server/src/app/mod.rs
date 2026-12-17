//! Application entry: runtime setup, serving and graceful shutdown.

mod run;
mod shutdown_signal;

pub use run::run;
pub use shutdown_signal::wait_for_shutdown_signal;
