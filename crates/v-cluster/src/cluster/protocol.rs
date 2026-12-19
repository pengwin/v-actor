use v_core::{message::MessageProcessingError, virtual_actor::ActorName};

use super::NodeId;

/// A message of the directory protocol to the owner or a host of one id.
///
/// The id travels encoded by the codec of the cluster, so that a node can find the directory
/// of the actor type by `actor` before it knows the type of the id.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DirectoryRequest {
    /// Name of the actor type.
    pub actor: ActorName,
    /// The actor id, encoded; empty for a request about every id.
    pub id: Vec<u8>,
    /// The membership epoch of the sender; 0 in a static cluster.
    pub epoch: u64,
    /// What the sender asks for.
    pub command: DirectoryCommand,
}

/// What a [`DirectoryRequest`] asks for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DirectoryCommand {
    /// To the owner: where the instance runs. A new instance goes to `placement`. `stale` is
    /// a generation the sender found gone or stopping; the owner first waits until that
    /// instance no longer exists.
    Resolve {
        /// Node for a new instance.
        placement: NodeId,
        /// Generation the sender could not deliver to.
        stale: Option<u64>,
    },
    /// To the owner: move the instance to the node `to`, and answer once it runs there.
    Migrate {
        /// Node for the next instance.
        to: NodeId,
    },
    /// To the owner: stop the instance without a next one, and answer once it is gone.
    Deactivate,
    /// To a host: create and start the instance `generation`, unless that generation was
    /// seen already, and answer once it started or is gone. A host that answered the rebuild
    /// of a later epoch than the sender's refuses it, as it does `Stop` and `Watch`.
    Activate {
        /// Generation of the instance.
        generation: u64,
    },
    /// To a host: stop the instance `generation` gracefully.
    Stop {
        /// Generation of the instance.
        generation: u64,
    },
    /// To a host: answer once the instance `generation` no longer exists.
    Watch {
        /// Generation of the instance.
        generation: u64,
    },
    /// To a host, from an owner that rebuilds its entries in the epoch of the request: report
    /// every instance of the actor type, and refuse what owners of earlier epochs send from now
    /// on. The id of the request is empty.
    Rebuild,
}

/// An instance a host reports to a rebuilding owner.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostedInstance {
    /// The actor id, encoded.
    pub id: Vec<u8>,
    /// Generation of the instance.
    pub generation: u64,
    /// Whether it finished its activation.
    pub activated: bool,
}

/// The answer to a [`DirectoryRequest`]; receiving it acknowledges the request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DirectoryReply {
    /// The instance `generation` runs on the node `node`.
    Placement {
        /// The host node.
        node: NodeId,
        /// Generation of the instance.
        generation: u64,
    },
    /// The instance `generation` finished its activation.
    Activated {
        /// Generation of the instance.
        generation: u64,
    },
    /// The instance `generation` no longer exists.
    Released {
        /// Generation of the instance.
        generation: u64,
    },
    /// The request was carried out.
    Done,
    /// The node does not own the id in its epoch `epoch`, or is fenced; the sender asks the
    /// owner of the id in that epoch once it applied it.
    NotOwner {
        /// Epoch of the node that answered.
        epoch: u64,
    },
    /// The host answered the rebuild of the later epoch `barrier` and refuses what an owner of
    /// an earlier epoch sends.
    StaleEpoch {
        /// Epoch of the latest rebuild the host answered.
        barrier: u64,
    },
    /// The owner has not applied the epoch of the sender yet, or rebuilds for longer than the
    /// sender waits; the sender asks again.
    NotYet,
    /// The instances a host runs, for a rebuilding owner.
    Rebuilt {
        /// Every instance of the actor type the host runs.
        instances: Vec<HostedInstance>,
    },
    /// The request could not be carried out.
    Failed {
        /// Why.
        reason: String,
    },
}

/// A message to the instance `generation` of an id, sent to the node that hosts it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HostedMessage<Id, M> {
    /// The actor id.
    pub id: Id,
    /// Generation of the instance the sender resolved.
    pub generation: u64,
    /// The message.
    pub message: M,
}

/// What the host did with a [`HostedMessage`].
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum HostedReply<R> {
    /// The instance accepted the message and, for a request, replied with this.
    Handled(R),
    /// The node does not run the instance, or it stopped taking messages; the sender asks the
    /// owner again.
    Bounced,
    /// The instance failed to handle the message.
    Processing(MessageProcessingError),
    /// The message could not be delivered.
    Failed(String),
}
