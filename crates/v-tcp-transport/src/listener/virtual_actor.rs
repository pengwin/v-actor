use v_actor_derive::VirtualActor;

use super::messages::{GetListenerStatus, Serve};

/// The server side of the TCP transport of the local node; one per node, with the id `()`.
#[derive(VirtualActor)]
#[v_core]
#[message(Serve)]
#[message(GetListenerStatus)]
pub struct ListenerVirtualActor;
