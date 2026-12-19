use crate::{message::MessageProcessingError, virtual_actor::ActorName};

use super::NodeId;

/// A message of the directory protocol to the owner or a host of one id.
///
/// The id travels encoded by the codec of the cluster, so that a node can find the directory
/// of the actor type by `actor` before it knows the type of the id.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DirectoryRequest {
    /// Name of the actor type.
    pub actor: ActorName,
    /// The actor id, encoded.
    pub id: Vec<u8>,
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
    /// seen already, and answer once it started or is gone.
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
