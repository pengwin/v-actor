//! An in-process network between the nodes of a test cluster that loses and repeats
//! directory requests on purpose.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::RwLock;
use v_core::{
    cluster::{
        ClusterError, ClusterNode, ClusterRegistry, Codec, DirectoryClient, DirectoryReply,
        DirectoryRequest, HostedReply, JsonCodec, MessageClient, NodeId,
    },
    message::{FromMessage, Message},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

/// Every `LOSE_REQUEST`-th directory request never arrives.
const LOSE_REQUEST: u64 = 3;
/// Every `LOSE_REPLY`-th directory request is carried out, but its answer is lost.
const LOSE_REPLY: u64 = 5;
/// Every `REPEAT`-th directory request arrives twice.
const REPEAT: u64 = 7;

/// Hands requests to the registry of the node they are sent to. Directory requests are lost
/// before or after they are carried out, and repeated, by a fixed pattern when `faulty`;
/// messages to actors always arrive once, as the protocol does not resend them. When
/// `incompatible`, every directory request is refused as by a node of another version.
#[derive(Default)]
pub struct MemoryNet {
    nodes: RwLock<Vec<(NodeId, ClusterRegistry)>>,
    calls: AtomicU64,
    faulty: bool,
    incompatible: AtomicBool,
}

impl MemoryNet {
    pub fn faulty() -> Self {
        Self {
            faulty: true,
            ..Self::default()
        }
    }

    /// Makes every node refuse directory requests as incompatible, or accept them again.
    pub fn set_incompatible(&self, incompatible: bool) {
        self.incompatible.store(incompatible, Ordering::SeqCst);
    }

    pub fn connect(&self, node: NodeId, registry: ClusterRegistry) {
        self.nodes.write().push((node, registry));
    }

    fn registry(&self, node: &NodeId) -> Result<ClusterRegistry, ClusterError> {
        self.nodes
            .read()
            .iter()
            .find(|(id, _)| id == node)
            .map(|(_, registry)| registry.clone())
            .ok_or_else(|| ClusterError::Transport(format!("no route to {node}")))
    }
}

impl DirectoryClient for MemoryNet {
    fn call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: &'a DirectoryRequest,
    ) -> BoxedSendFuture<'a, Result<DirectoryReply, ClusterError>> {
        Box::pin(async move {
            let registry = self.registry(&node.id)?;
            if self.incompatible.load(Ordering::SeqCst) {
                return Err(ClusterError::Incompatible {
                    node: node.id.clone(),
                    reason: "refused on purpose".to_owned(),
                });
            }
            let call = self.calls.fetch_add(1, Ordering::Relaxed) + 1;
            if self.faulty && call.is_multiple_of(LOSE_REQUEST) {
                return Err(ClusterError::Transport("request lost".to_owned()));
            }
            if self.faulty && call.is_multiple_of(REPEAT) {
                let (first, _) = futures_lite::future::zip(
                    registry.handle(request.clone()),
                    registry.handle(request.clone()),
                )
                .await;
                return Ok(first);
            }
            let reply = registry.handle(request.clone()).await;
            if self.faulty && call.is_multiple_of(LOSE_REPLY) {
                return Err(ClusterError::Transport("reply lost".to_owned()));
            }
            Ok(reply)
        })
    }
}

impl MessageClient for MemoryNet {
    type Codec = JsonCodec;

    fn deliver<'a, A, M>(
        &'a self,
        node: &'a ClusterNode,
        id: &'a A::Id,
        generation: u64,
        message: &'a [u8],
        wait_reply: bool,
    ) -> BoxedSendFuture<'a, Result<HostedReply<Option<M::Result>>, ClusterError>>
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        Box::pin(async move {
            let directory = self
                .registry(&node.id)?
                .directory::<A>()
                .ok_or_else(|| ClusterError::Transport(format!("{} has no such actor", node.id)))?;
            let message = JsonCodec::decode::<M>(message)?;
            Ok(directory
                .deliver_hosted(id, generation, message, wait_reply)
                .await)
        })
    }
}
