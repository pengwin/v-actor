use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    context::{MessageContext, RequestContext, RuntimeContext},
    mailbox::{ActorStoppedReasons, MailboxSenderError},
    message::{FromMessage, Message, MessageEnvelope, MessageName},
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
    id: A::Id,
    //registry: VirtualActorRegistry<R>,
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
        id: &A::Id,
        registry: &VirtualActorRegistry<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Self {
        Self {
            id: id.clone(),
            //registry: registry.clone(),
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
    fn name(&self) -> Option<ActorName> {
        self.weak_handle.name()
    }

    fn id(&self) -> &<A as VirtualActor>::Id {
        &self.id
    }

    fn send_envelope<'a>(
        &'a self,
        envelope: <A as VirtualActor>::Envelope<R>,
    ) -> EnvelopeFuture<'a, R, A>
    where
        Self: 'a,
    {
        let fut = async {
            let message_name = envelope.message_name();
            let request_ctx = envelope.request_context();
            let handle = self.handle(&message_name, request_ctx).await?;

            handle.send(envelope).await.map_err(|err| {
                ActorAddressError::from_send_err::<A>(&self.id, &message_name, err.error)
            })?;
            Result::<(), ActorAddressError>::Ok(())
        };

        let fut = async { Some(fut.await) };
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
    pub async fn dispatch_local<M>(&self, msg: MessageContext<R, M>) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.handle(&M::name(), &msg.request_context).await?;
        handle.dispatch_message(msg).await.map_err(|err| {
            ActorAddressError::from_send_err::<A>(&self.id, &M::name(), err.error)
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
    pub async fn send_local<M>(&self, msg: MessageContext<R, M>) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.handle(&M::name(), &msg.request_context).await?;
        let res = handle.send_message(msg).await;

        match res {
            Ok(res) => Ok(res),
            Err(e) => self.handle_error(e, handle).await,
        }
    }

    async fn handle_error<M>(
        &self,
        err: ErrWithData<MessageContext<R, M>, MessageSendError>,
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
            &self.id,
            &M::name(),
            err.error,
        ))
    }

    /// Returns the actor handle or gets the new from registry if the old one is dropped.
    async fn handle(
        &self,
        message_name: &MessageName,
        request_ctx: &RequestContext<R>,
    ) -> Result<ActorHandle<R, A>, ActorAddressError> {
        if let Some(handle) = self.weak_handle.upgrade() {
            return Ok(handle);
        }
        // actor handle is dropped, need to re-create it
        let new_weak = self.weak_from_reg(message_name, request_ctx).await?;
        let (new_weak, handle) = self.upgrade_weak_with_retry(message_name, new_weak, request_ctx).await?;

        self.weak_handle.swap(new_weak);

        Ok(handle)
    }

    async fn weak_from_reg(
        &self,
        message_name: &MessageName,
        request_ctx: &RequestContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorAddressError> {
        /*self.registry
            .get::<A>(self.id.clone(), request_ctx, &self.runtime_ctx)
            .await
            .map_err(|err| ActorAddressError::from_activation_err::<A>(&self.id, message_name, err))*/
            Err(ActorAddressError::from_not_supported::<A>(&self.id, message_name))
    }

    async fn upgrade_weak_with_retry(
        &self,
        message_name: &MessageName,
        weak_handle: WeakActorHandle<R, A>,
        request_ctx: &RequestContext<R>,
    ) -> Result<(WeakActorHandle<R, A>, ActorHandle<R, A>), ActorAddressError> {
        if let Some(handle) = weak_handle.upgrade() {
            return Ok((weak_handle, handle));
        }
        // actor handle is dropped, need to re-create it
        let new_weak = self.weak_from_reg(message_name, request_ctx).await?;
        let Some(handle) = new_weak.upgrade() else {
            return Err(ActorAddressError::handle_dropped::<A>(
                &self.id,
                message_name,
            ));
        };

        Ok((new_weak, handle))
    }

    async fn retry_send<M>(&self, msg: MessageContext<R, M>) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        // get new handle
        let handle = self.handle(&M::name(), &msg.request_context).await?;
        handle
            .send_message(msg)
            .await
            .map_err(|e| ActorAddressError::from_send_err::<A>(&self.id, &M::name(), e.error))
    }
}
