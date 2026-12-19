use std::{io::Cursor, rc::Rc};

use v_core::cluster::{ClusterNode, NodeId};

use super::MembershipCommand;
use crate::state_machine::MembershipStateMachine;

openraft::declare_raft_types!(
    /// The openraft type configuration of the membership log: nodes are identified by their
    /// [`NodeId`] and described by their [`ClusterNode`].
    pub MembershipTypes:
        D = MembershipCommand,
        R = (),
        NodeId = NodeId,
        Node = ClusterNode,
);

/// The Raft node of the membership log.
pub type Raft = openraft::Raft<MembershipTypes, Rc<MembershipStateMachine>>;
/// Contents of a snapshot: the encoded state machine.
pub type SnapshotData = Cursor<Vec<u8>>;
/// Id of a log entry.
pub type LogId = openraft::alias::LogIdOf<MembershipTypes>;
/// A log entry.
pub type Entry = <MembershipTypes as openraft::RaftTypeConfig>::Entry;
/// What a log entry carries.
pub type EntryPayload = openraft::alias::EntryPayloadOf<MembershipTypes>;
/// A vote of a node.
pub type Vote = <MembershipTypes as openraft::RaftTypeConfig>::Vote;
/// The voters and learners with the id of the entry that set them.
pub type StoredMembership = openraft::alias::StoredMembershipOf<MembershipTypes>;
/// What a snapshot covers.
pub type SnapshotMeta = openraft::alias::SnapshotMetaOf<MembershipTypes>;
/// A snapshot.
pub type Snapshot = openraft::alias::SnapshotOf<MembershipTypes, SnapshotData>;
/// Callback that tells openraft that appended entries are stored.
pub type IoFlushed = openraft::storage::IOFlushed<MembershipTypes>;
/// An entry to apply with the responder of its client.
pub type EntryResponder = openraft::storage::EntryResponder<MembershipTypes>;
/// The state of the log.
pub type LogState = openraft::storage::LogState<MembershipTypes>;
/// Request to append entries.
pub type AppendEntriesRequest = openraft::raft::AppendEntriesRequest<MembershipTypes>;
/// Outcome of appending entries.
pub type AppendResult = openraft::raft::AppendResult<MembershipTypes>;
/// Request for a vote.
pub type VoteRequest = openraft::raft::VoteRequest<MembershipTypes>;
/// Answer to a vote request.
pub type VoteResponse = openraft::raft::VoteResponse<MembershipTypes>;
/// Answer to an installed snapshot.
pub type SnapshotResponse = openraft::raft::SnapshotResponse<MembershipTypes>;
/// Failure of a call to another node.
pub type RpcError = openraft::errors::RPCError<MembershipTypes>;
/// Failure of sending a snapshot.
pub type StreamingError = openraft::errors::StreamingError<MembershipTypes>;
