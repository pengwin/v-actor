//! Server side of a static cluster node: the directory protocol and messages to the
//! instances the node hosts, over HTTP.

mod handler;
mod router;

pub use router::ClusterRouter;
