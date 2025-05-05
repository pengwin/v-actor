use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    context::RuntimeContext,
    mailbox::{ActorStoppedReasons, MailboxSenderError},
    message::{Envelope, FromMessage, Message, MessageName},
    registry::VirtualActorRegistry,
    utils::ErrWithData,
    virtual_actor::{
        ActorName, EnvelopeFuture, MessageSendError, VirtualActor, VirtualActorAddress,
    },
};

use crate::virtual_actor::ActorAddressError;

/// [`Actor`] address
pub struct LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    inner: Inner<R, A>,
}

impl<R, A> LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor address.
    pub fn new(
        id: &A::Id,
        registry: &VirtualActorRegistry<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Self {
        let inner = Inner {
            id: id.clone(),
            registry: registry.clone(),
            weak_handle: WeakActorHandle::default(),
            runtime_ctx: runtime_ctx.clone(),
        };
        Self { inner }
    }
}

impl<R, A> VirtualActorAddress<R, A> for LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn name(&self) -> Option<ActorName> {
        self.inner.weak_handle.name()
    }

    fn id(&self) -> &<A as VirtualActor>::Id {
        &self.inner.id
    }

    fn send_envelope<'a>(
        &'a self,
        envelope: <A as VirtualActor>::Envelope<R>,
    ) -> EnvelopeFuture<'a, R, A>
    where
        <A as VirtualActor>::Envelope<R>: 'a,
        Self: 'a,
    {
        let fut = async {
            let message_name = envelope.message_name();
            let handle = self.handle(&message_name).await?;

            handle.send(envelope).await.map_err(|err| {
                ActorAddressError::from_send_err::<A>(&self.inner.id, &message_name, err.error)
            })?;
            Ok(())
        };

        let fut = async { Ok(fut.await) };
        EnvelopeFuture::new(fut)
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
        let handle = self.handle(&M::name()).await?;
        handle.dispatch_message(msg).await.map_err(|err| {
            ActorAddressError::from_send_err::<A>(&self.inner.id, &M::name(), err.error)
        })?;
        Ok(())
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
        let handle = self.handle(&M::name()).await?;
        let res = handle.send_message(msg).await;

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

        Err(ActorAddressError::from_send_err::<A>(
            &self.inner.id,
            &M::name(),
            err.error,
        ))
    }

    /// Returns the actor handle or gets the new from registry if the old one is dropped.
    async fn handle(
        &self,
        message_name: &MessageName,
    ) -> Result<ActorHandle<R, A>, ActorAddressError> {
        if let Some(handle) = self.inner.weak_handle.upgrade() {
            return Ok(handle);
        }
        // actor handle is dropped, need to re-create it
        let new_weak = self.weak_from_reg(message_name).await?;
        let (new_weak, handle) = self.upgrade_weak_with_retry(message_name, new_weak).await?;

        self.inner.weak_handle.swap(new_weak);

        Ok(handle)
    }

    async fn weak_from_reg(
        &self,
        message_name: &MessageName,
    ) -> Result<WeakActorHandle<R, A>, ActorAddressError> {
        self.inner
            .registry
            .get::<A>(self.inner.id.clone(), &self.inner.runtime_ctx)
            .await
            .map_err(|err| {
                ActorAddressError::from_activation_err::<A>(&self.inner.id, message_name, err)
            })
    }

    async fn upgrade_weak_with_retry(
        &self,
        message_name: &MessageName,
        weak_handle: WeakActorHandle<R, A>,
    ) -> Result<(WeakActorHandle<R, A>, ActorHandle<R, A>), ActorAddressError> {
        if let Some(handle) = weak_handle.upgrade() {
            return Ok((weak_handle, handle));
        }
        // actor handle is dropped, need to re-create it
        let new_weak = self.weak_from_reg(message_name).await?;
        let Some(handle) = new_weak.upgrade() else {
            return Err(ActorAddressError::handle_dropped::<A>(
                &self.inner.id,
                message_name,
            ));
        };

        Ok((new_weak, handle))
    }

    async fn retry_send<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        // get new handle
        let handle = self.handle(&M::name()).await?;
        handle
            .send_message(msg)
            .await
            .map_err(|e| ActorAddressError::from_send_err::<A>(&self.inner.id, &M::name(), e.error))
    }
}

struct Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    id: A::Id,
    registry: VirtualActorRegistry<R>,
    weak_handle: WeakActorHandle<R, A>,
    runtime_ctx: RuntimeContext<R>,
}
