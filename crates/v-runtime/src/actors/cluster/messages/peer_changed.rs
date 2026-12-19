use serde::{Deserialize, Serialize};
use v_actor_derive::Message;
use v_core::cluster::PeerStatus;

/// A transport reports the new status of a peer.
#[derive(Message, Serialize, Deserialize)]
#[v_core]
pub struct PeerChanged(pub PeerStatus);
