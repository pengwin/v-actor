use super::NodeId;

/// How the local node stands with a peer it sends to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PeerState {
    /// No connection was asked for yet.
    Idle,
    /// A connection is open and its handshake passed.
    Connected,
    /// The last attempt failed; the next one is due after a pause.
    Backoff {
        /// Why the last attempt failed.
        reason: String,
        /// Pause before the next attempt, in milliseconds.
        retry_in_ms: u64,
    },
    /// The peer refused the handshake, or this node refused its answer: another protocol
    /// version, codec or cluster configuration. Attempts go on at the longest pause, so the
    /// peer is reached once it is redeployed.
    Incompatible {
        /// Why the handshake failed.
        reason: String,
    },
    /// The node stopped and closed the connection.
    Stopped,
}

/// What the local node knows of one peer, for observability.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PeerStatus {
    /// The peer.
    pub node: NodeId,
    /// Its state.
    pub state: PeerState,
    /// Connections opened after the first one.
    pub reconnects: u64,
    /// Attempts that failed in a row; zero while connected.
    pub failures: u32,
    /// Requests sent on the connection and not answered yet.
    pub in_flight: usize,
}
