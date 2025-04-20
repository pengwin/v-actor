//! [`VirtualActorAddress`] trait implementation for local actor.

use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    context::RuntimeContext,
    mailbox::{ActorStoppedReasons, MailboxSenderError},
    message::{FromMessage, Message},
    registry::VirtualActorRegistry,
    utils::ErrWithData,
    virtual_actor::{ActorName, MessageSendError, VirtualActor, VirtualActorAddress},
};

use crate::virtual_actor::ActorAddressError;

/// [`Actor`] address
pub struct LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    id: A::Id,
    registry: VirtualActorRegistry<R>,
    weak_handle: WeakActorHandle<R, A>,
    runtime_ctx: RuntimeContext<R>,
}

impl<R, A> LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor address.
    pub fn new(
        id: A::Id,
        registry: &VirtualActorRegistry<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Self {
        Self {
            id,
            registry: registry.clone(),
            weak_handle: WeakActorHandle::default(),
            runtime_ctx: runtime_ctx.clone(),
        }
    }
}

impl<R, A> VirtualActorAddress<R, A> for LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    async fn dispatch<M>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned,
    {
        self.dispatch_inner(msg).await
    }

    /// Sends a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    async fn send<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    {
        self.send_inner(msg).await
    }

    fn name(&self) -> ActorName {
        self.weak_handle.name().unwrap_or("Actor Dropped")
    }
}

impl<R, A> LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Dispatches a message to the local actor.
    /// Message doesn't need to be `Send` because it is sent to the local actor and serializable.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch_local<M>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        self.dispatch_inner(msg).await
    }

    /// Sends a message to the local actor.
    /// Message doesn't need to be `Send` because it is sent to the local actor and serializable.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn send_local<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        self.send_inner(msg).await
    }

    async fn dispatch_inner<M>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.handle::<M>().await?;
        handle
            .dispatch(msg)
            .await
            .map_err(|err| ActorAddressError::from_send_err::<A, M>(&self.id, err.error))?;
        Ok(())
    }

    async fn send_inner<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.handle::<M>().await?;
        let res = handle.send(msg).await;

        match res {
            Ok(res) => Ok(res),
            Err(e) => self.handle_error(e, handle).await,
        }
    }

    async fn handle_error<M>(
        &self,
        err: ErrWithData<M, MessageSendError>,
        handle: ActorHandle<R, A>,
    ) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        if let (
            Some(msg),
            MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(reason)),
        ) = (err.data, &err.error)
        {
            // if the actor is gracefully stopped, we need to wait for it to finish
            if reason == &ActorStoppedReasons::GracefulCancellationRequested
                && !handle.is_finished()
            {
                handle.wait_for_finish().await;
            }
            return self.retry_send(msg).await;
        }

        Err(ActorAddressError::from_send_err::<A, M>(
            &self.id, err.error,
        ))
    }

    /// Returns the actor handle or gets the new from registry if the old one is dropped.
    async fn handle<M: Message>(&self) -> Result<ActorHandle<R, A>, ActorAddressError> {
        if let Some(handle) = self.weak_handle.upgrade() {
            return Ok(handle);
        }
        // actor handle is dropped, need to re-create it
        let new_weak = self.weak_from_reg::<M>().await?;
        let (new_weak, handle) = self.upgrade_weak_with_retry::<M>(new_weak).await?;

        self.weak_handle.swap(new_weak);

        Ok(handle)
    }

    async fn weak_from_reg<M: Message>(&self) -> Result<WeakActorHandle<R, A>, ActorAddressError> {
        self.registry
            .get::<A>(self.id.clone(), &self.runtime_ctx)
            .await
            .map_err(|err| ActorAddressError::from_activation_err::<A, M>(&self.id, err))
    }

    async fn upgrade_weak_with_retry<M: Message>(
        &self,
        weak_handle: WeakActorHandle<R, A>,
    ) -> Result<(WeakActorHandle<R, A>, ActorHandle<R, A>), ActorAddressError> {
        if let Some(handle) = weak_handle.upgrade() {
            return Ok((weak_handle, handle));
        }
        // actor handle is dropped, need to re-create it
        let new_weak = self.weak_from_reg::<M>().await?;
        let Some(handle) = new_weak.upgrade() else {
            return Err(ActorAddressError::handle_dropped::<A, M>(&self.id));
        };

        Ok((new_weak, handle))
    }

    async fn retry_send<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        // get new handle
        let handle = self.handle::<M>().await?;
        handle
            .send(msg)
            .await
            .map_err(|e| ActorAddressError::from_send_err::<A, M>(&self.id, e.error))
    }
}
