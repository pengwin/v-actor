use std::sync::Arc;

use v_actor_derive::Message;
use v_core::cluster::{ClusterError, PeerStatus};

use crate::client::Connection;

/// The open connection to a peer; clients keep it and send on it without the actor.
#[derive(Clone)]
pub struct PeerConnection(pub(crate) Arc<Connection>);

/// Asks for the connection to the peer: the open one, or a new one if the last attempt is
/// far enough back. Fails at once while the actor waits before its next attempt.
#[derive(Message)]
#[v_core]
#[result(Result<PeerConnection, ClusterError>)]
pub struct Connect;

/// The pause after a failed attempt is over: try again.
#[derive(Message)]
#[v_core]
pub struct Reconnect;

/// The connection opened as the `epoch`-th one failed or was closed by the peer.
#[derive(Message)]
#[v_core]
pub struct ConnectionLost {
    /// Which connection; a later one is not affected.
    pub epoch: u64,
}

/// Asks for the [`PeerStatus`] of the peer.
#[derive(Message)]
#[v_core]
#[result(PeerStatus)]
pub struct GetPeerStatus;
