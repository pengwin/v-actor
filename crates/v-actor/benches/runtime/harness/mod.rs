//! What every benchmark needs: the caller runtime, the actor node and criterion glue.

mod caller;
mod node;

pub use caller::{BenchResult, Caller, SHUTDOWN_TIMEOUT, join_all, share};
pub use node::Node;
