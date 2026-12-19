use v_actor_derive::VirtualActor;

use super::messages::{Connect, ConnectionLost, GetPeerStatus, Reconnect};

/// The connection of the local node to the peer whose id is the actor id.
#[derive(VirtualActor)]
#[v_core]
#[message(Connect)]
#[message(Reconnect)]
#[message(ConnectionLost)]
#[message(GetPeerStatus)]
#[id(v_core::cluster::NodeId)]
pub struct PeerVirtualActor;
