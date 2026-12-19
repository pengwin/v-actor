use std::sync::Arc;

use parking_lot::RwLock;

use v_core::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

use super::{ClusterDirectory, ClusterError, ClusterPlacement, Codec, HostedReply, MessageClient};

/// Sends to one actor id from one node of the cluster, wherever its instance runs.
///
/// The address asks the owner of the id where the instance runs, keeps the answer, and sends
/// to the host node, or straight into the mailbox when that is this node. A message leaves
/// only once the previous one was accepted, so the actor handles them in the order they were
/// sent. A message the instance refuses because it is stopping or gone comes back; the
/// address then asks the owner again, which answers once that instance is gone and the next
/// one runs. A message is never sent twice: if the network fails while a message is on its
/// way, the address returns the error instead of guessing whether it arrived.
pub struct ClusterAddress<A: VirtualActor, C> {
    id: A::Id,
    directory: ClusterDirectory<A>,
    client: Arc<C>,
    cached: RwLock<Option<ClusterPlacement>>,
}

impl<A: VirtualActor, C: MessageClient> ClusterAddress<A, C> {
    pub(super) const fn new(id: A::Id, directory: ClusterDirectory<A>, client: Arc<C>) -> Self {
        Self {
            id,
            directory,
            client,
            cached: RwLock::new(None),
        }
    }

    /// The actor id.
    #[must_use]
    pub const fn id(&self) -> &A::Id {
        &self.id
    }

    /// Sends a message and waits for the reply.
    ///
    /// # Errors
    ///
    /// Returns an error when the actor cannot be placed, the message cannot be delivered, or
    /// the actor fails to handle it.
    pub async fn ask<M>(&self, message: M) -> Result<M::Result, ClusterError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        self.deliver::<M>(&message, true)
            .await?
            .ok_or_else(|| ClusterError::UnexpectedReply("a request got no reply".to_owned()))
    }

    /// Sends a message and returns once the instance accepted it.
    ///
    /// # Errors
    ///
    /// Returns an error when the actor cannot be placed or the message cannot be delivered.
    pub async fn tell<M>(&self, message: M) -> Result<(), ClusterError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        self.deliver::<M>(&message, false).await.map(|_| ())
    }

    /// Sends `message` until an instance takes it. It is kept encoded: a message the instance
    /// refused may go to another node next.
    async fn deliver<M>(
        &self,
        message: &M,
        wait_reply: bool,
    ) -> Result<Option<M::Result>, ClusterError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        let encoded = C::Codec::encode(message)?;
        let mut stale = None;
        loop {
            let placement = self.target(stale).await?;
            let config = self.directory.config();
            let reply = if config.is_local(&placement.node) {
                let message = C::Codec::decode::<M>(&encoded)?;
                self.directory
                    .deliver_hosted(&self.id, placement.generation, message, wait_reply)
                    .await
            } else {
                let node = config
                    .node(&placement.node)
                    .ok_or_else(|| ClusterError::UnknownNode(placement.node.clone()))?;
                let delivered = self
                    .client
                    .deliver::<A, M>(node, &self.id, placement.generation, &encoded, wait_reply)
                    .await;
                // The host may be gone for good: the next message asks the owner again.
                delivered.inspect_err(|_| self.forget(&placement))?
            };
            match reply {
                HostedReply::Handled(result) => return Ok(result),
                HostedReply::Bounced => {
                    self.forget(&placement);
                    stale = Some(placement.generation);
                }
                HostedReply::Processing(err) => return Err(ClusterError::Processing(err)),
                HostedReply::Failed(reason) => return Err(ClusterError::Delivery(reason)),
            }
        }
    }

    /// The instance to send to: the one the address knows, or the one the owner names once
    /// the instance `stale` is gone.
    async fn target(&self, stale: Option<u64>) -> Result<ClusterPlacement, ClusterError> {
        if stale.is_none()
            && let Some(cached) = self.cached.read().clone()
        {
            return Ok(cached);
        }
        let placement = self.directory.resolve_after(&self.id, stale).await?;
        *self.cached.write() = Some(placement.clone());
        Ok(placement)
    }

    fn forget(&self, placement: &ClusterPlacement) {
        let mut cached = self.cached.write();
        if cached.as_ref() == Some(placement) {
            *cached = None;
        }
    }
}
