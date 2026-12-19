//! Types of the Raft log of membership: the commands and the openraft type configuration.

mod command;
mod config;

pub use command::MembershipCommand;
pub use config::*;
