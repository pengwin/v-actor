use parking_lot::RwLock;

use crate::{
    context::{ActorRef, ActorSender, MessageContext},
    mailbox::MailboxSenderError,
    message::{FromMessage, Message},
    utils::Promise,
    virtual_actor::{MessageSendError, VirtualActor},
};

use super::{DirectoryError, Placement, ShardedDirectory};

/// Sends to one actor id through a [`ShardedDirectory`].
///
/// A message leaves only once the previous one sent through the same address was accepted,
/// so the actor handles them in the order they were sent. A message the instance refuses
/// because it is stopping goes back to the address, which waits until that instance is gone
/// and asks the directory again: during a migration the directory parks it until the next
/// instance runs, and the old instance handles what it accepted before it ends.
pub struct DirectoryAddress<A: VirtualActor> {
    id: A::Id,
    directory: ShardedDirectory<A>,
    // Read on every send, written only when the instance changes.
    cached: RwLock<Option<Target<A>>>,
}

/// The instance the address sends to.
struct Target<A: VirtualActor> {
    placement: Placement,
    actor_ref: ActorRef<A>,
    sender: Option<ActorSender<A>>,
}

impl<A: VirtualActor> DirectoryAddress<A> {
    pub(super) const fn new(id: A::Id, directory: ShardedDirectory<A>) -> Self {
        Self {
            id,
            directory,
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
    /// Returns an error when the actor cannot be started, the message cannot be delivered, or
    /// the actor fails to handle it.
    pub async fn ask<M>(&self, message: M) -> Result<M::Result, DirectoryError>
    where
        M: Message,
        A::Envelope: FromMessage<M>,
    {
        let (tx, rx) = Promise::new();
        let context: MessageContext<M> = message.into();
        self.deliver((context, Some(tx.into())).into()).await?;
        Ok(rx.wait().await??)
    }

    /// Sends a message without waiting for the reply.
    ///
    /// # Errors
    ///
    /// Returns an error when the actor cannot be started or the message cannot be delivered.
    pub async fn tell<M>(&self, message: M) -> Result<(), DirectoryError>
    where
        M: Message,
        A::Envelope: FromMessage<M>,
    {
        let context: MessageContext<M> = message.into();
        self.deliver((context, None).into()).await
    }

    async fn deliver(&self, envelope: A::Envelope) -> Result<(), DirectoryError> {
        match self.try_send_cached(envelope) {
            Ok(()) => Ok(()),
            Err(envelope) => self.deliver_slow(envelope).await,
        }
    }

    /// Puts the envelope into the mailbox of the running instance the address knows, if it
    /// has room now.
    fn try_send_cached(&self, envelope: A::Envelope) -> Result<(), A::Envelope> {
        match self.cached.read().as_ref().and_then(|t| t.sender.as_ref()) {
            Some(sender) => sender.try_send(envelope),
            None => Err(envelope),
        }
    }

    async fn deliver_slow(&self, mut envelope: A::Envelope) -> Result<(), DirectoryError> {
        loop {
            let (placement, actor_ref) = self.target().await?;
            match actor_ref.send(envelope).await {
                Ok(()) => return Ok(()),
                Err(err) => {
                    let bounced = matches!(
                        err.error,
                        MessageSendError::MailboxSendError(
                            MailboxSenderError::ActorStopped(_)
                                | MailboxSenderError::SenderError(_)
                        )
                    );
                    match err.data {
                        Some(returned) if bounced => {
                            envelope = returned;
                            self.forget(placement);
                            self.directory
                                .released(&self.id, placement.generation, &actor_ref)
                                .await?;
                        }
                        _ => return Err(err.error.into()),
                    }
                }
            }
        }
    }

    async fn target(&self) -> Result<(Placement, ActorRef<A>), DirectoryError> {
        let cached = self
            .cached
            .read()
            .as_ref()
            .map(|target| (target.placement, target.actor_ref.clone()));
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let (placement, actor_ref) = self.directory.resolve(&self.id).await?;
        *self.cached.write() = Some(Target {
            placement,
            actor_ref: actor_ref.clone(),
            sender: actor_ref.sender(),
        });
        Ok((placement, actor_ref))
    }

    fn forget(&self, placement: Placement) {
        let mut cached = self.cached.write();
        if cached
            .as_ref()
            .is_some_and(|target| target.placement == placement)
        {
            *cached = None;
        }
    }
}
