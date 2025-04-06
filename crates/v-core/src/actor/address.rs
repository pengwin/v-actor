use v_async_runtime::AsyncRuntime;

use crate::{
    message::{FromMessage, Message},
    registry::VirtualActorRegistry,
    virtual_actor::{ActorHandle, VirtualActor, WeakActorHandle},
};

use super::error::ActorAddressError;

type Envelope<R, A> = <A as VirtualActor>::Envelope<R>;

/// [`Actor`] address
pub struct ActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    inner: Inner<R, A>,
}

impl<R, A> ActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor address.
    pub fn new(
        registry: &VirtualActorRegistry<R>,
        id: A::Id,
        weak_handle: WeakActorHandle<R, A>,
    ) -> Self {
        Self {
            inner: Inner::new(registry, id, weak_handle),
        }
    }

    /// Dispatches an envelope to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch_envelope(
        &self,
        envelope: Envelope<R, A>,
    ) -> Result<(), ActorAddressError> {
        self.inner.dispatch_envelope(envelope).await
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.dispatch(msg).await
    }

    /// Sends a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.send(msg).await
    }
}

struct Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    registry: VirtualActorRegistry<R>,
    id: A::Id,
    weak_handle: WeakActorHandle<R, A>,
}

impl<R, A> Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    pub fn new(
        registry: &VirtualActorRegistry<R>,
        id: A::Id,
        weak_handle: WeakActorHandle<R, A>,
    ) -> Self {
        Self {
            registry: registry.clone(),
            id,
            weak_handle,
        }
    }

    pub async fn dispatch_envelope(
        &self,
        envelope: Envelope<R, A>,
    ) -> Result<(), ActorAddressError> {
        let handle = self.handle().await?;
        handle.dispatch_envelope(envelope).await?;

        Ok(())
    }

    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let handle = self.handle().await?;
        handle.dispatch(msg).await?;
        Ok(())
    }

    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let handle = self.handle().await?;
        let res = handle.send(msg).await?;
        Ok(res)
    }

    async fn handle(&self) -> Result<ActorHandle<R, A>, ActorAddressError> {
        if let Some(handle) = self.weak_handle.upgrade() {
            Ok(handle)
        } else {
            // actor handle is dropped, need to re-create it
            let new_weak = self.registry.get::<A>(self.id.clone()).await?;
            let handle = new_weak
                .upgrade()
                .ok_or(ActorAddressError::ActorHandleDropped)?;
            let _old_weak = self.weak_handle.swap(new_weak);
            Ok(handle)
        }
    }
}
