use openraft::raft::{AppendError, ConflictHint};
use v_core::cluster::{ClusterError, Member, Membership, NodeId};

use crate::types::{
    AppendEntriesRequest, AppendResult, LogId, SnapshotMeta, SnapshotResponse, Vote, VoteRequest,
    VoteResponse,
};

/// A Raft message from one node to another, encoded with postcard.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum RaftRequest {
    /// The leader replicates entries or sends a heartbeat.
    Append(AppendEntriesRequest),
    /// A candidate asks for a vote.
    Vote(VoteRequest),
    /// A node that may become a candidate asks whether it would get votes.
    PreVote(VoteRequest),
    /// The leader sends its whole state machine.
    Snapshot {
        /// Vote of the leader.
        vote: Vote,
        /// What the snapshot covers.
        meta: SnapshotMeta,
        /// The encoded state machine.
        data: Vec<u8>,
    },
    /// A node asks the leader to register it as a member.
    Join(Member),
    /// A node asks the leader to remove a member.
    Remove(NodeId),
    /// A member asks the leader to renew the lease of its incarnation.
    Renew(Member),
}

/// The answer to a [`RaftRequest`]. Failures travel as text: the caller only reports them.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum RaftResponse {
    /// Answer to [`RaftRequest::Append`].
    Append(Result<AppendReply, String>),
    /// Answer to [`RaftRequest::Vote`] and [`RaftRequest::PreVote`].
    Vote(Result<VoteResponse, String>),
    /// Answer to [`RaftRequest::Snapshot`].
    Snapshot(Result<SnapshotResponse, String>),
    /// Answer to [`RaftRequest::Join`] and [`RaftRequest::Remove`]: the membership with the
    /// change.
    Change(Result<Membership, ChangeError>),
    /// Answer to [`RaftRequest::Renew`]: the leader granted the renewal.
    Renew(Result<(), ChangeError>),
}

/// Why a membership change was not carried out.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ChangeError {
    /// The node is no leader; `leader` is the one it knows of.
    NotLeader {
        /// The leader, if known.
        leader: Option<NodeId>,
    },
    /// The incarnation that asked is no registered member (any more).
    NotMember,
    /// The change failed.
    Failed(String),
}

impl From<ChangeError> for ClusterError {
    fn from(err: ChangeError) -> Self {
        match err {
            ChangeError::NotLeader { leader } => Self::Membership(format!(
                "not the leader; the leader is {}",
                leader.map_or_else(|| "unknown".to_owned(), |leader| leader.to_string())
            )),
            ChangeError::NotMember => Self::Membership("not a registered member".to_owned()),
            ChangeError::Failed(reason) => Self::Membership(reason),
        }
    }
}

/// An [`AppendResult`], which openraft does not serialize, in a form that travels.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AppendReply {
    /// The follower accepted the entries up to this log id.
    Accepted(Option<LogId>),
    /// The follower's log does not hold the request's previous log id.
    Conflict {
        /// The previous log id of the rejected request.
        log_id: LogId,
        /// The log ids of the conflict hint of the follower, if it sent one.
        hint: Option<Vec<LogId>>,
    },
    /// The follower has a higher vote than the leader.
    HigherVote(Vote),
}

impl From<AppendResult> for AppendReply {
    fn from(result: AppendResult) -> Self {
        match result {
            Ok(log_id) => Self::Accepted(log_id),
            Err(AppendError::Conflict { log_id, hint }) => Self::Conflict {
                log_id,
                hint: hint.map(|hint| hint.log_ids),
            },
            Err(AppendError::HigherVote(vote)) => Self::HigherVote(vote),
        }
    }
}

impl From<AppendReply> for AppendResult {
    fn from(reply: AppendReply) -> Self {
        match reply {
            AppendReply::Accepted(log_id) => Ok(log_id),
            AppendReply::Conflict { log_id, hint } => Err(AppendError::Conflict {
                log_id,
                hint: hint.map(ConflictHint::new),
            }),
            AppendReply::HigherVote(vote) => Err(AppendError::HigherVote(vote)),
        }
    }
}

impl RaftRequest {
    /// The request encoded for the wire.
    ///
    /// # Errors
    ///
    /// Returns an error when the request cannot be encoded.
    pub fn encode(&self) -> Result<Vec<u8>, ClusterError> {
        postcard::to_allocvec(self).map_err(|err| ClusterError::Serialization(err.to_string()))
    }

    /// The request decoded from `bytes`.
    ///
    /// # Errors
    ///
    /// Returns an error when `bytes` hold no request.
    pub fn decode(bytes: &[u8]) -> Result<Self, ClusterError> {
        postcard::from_bytes(bytes).map_err(|err| ClusterError::Serialization(err.to_string()))
    }
}

impl RaftResponse {
    /// The answer encoded for the wire.
    ///
    /// # Errors
    ///
    /// Returns an error when the answer cannot be encoded.
    pub fn encode(&self) -> Result<Vec<u8>, ClusterError> {
        postcard::to_allocvec(self).map_err(|err| ClusterError::Serialization(err.to_string()))
    }

    /// The answer decoded from `bytes`.
    ///
    /// # Errors
    ///
    /// Returns an error when `bytes` hold no answer.
    pub fn decode(bytes: &[u8]) -> Result<Self, ClusterError> {
        postcard::from_bytes(bytes).map_err(|err| ClusterError::Serialization(err.to_string()))
    }
}
