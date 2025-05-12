use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    context::{MessageContext, RequestContext, RuntimeContext},
    mailbox::{ActorStoppedReasons, MailboxSenderError},
    message::{FromMessage, Message, MessageEnvelope, MessageName},
    utils::ErrWithData,
    virtual_actor::{
        ActorName, EnvelopeSendFuture, MessageSendError, VirtualActor, VirtualActorAddress,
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
    weak_handle: WeakActorHandle<R, A>,
    runtime_ctx: RuntimeContext<R>,
}

impl<R, A> LocalActorAddress<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor address.
    pub fn new(id: &A::Id, runtime_ctx: &RuntimeContext<R>) -> Self {
        Self {
            id: id.clone(),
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

    #[tracing::instrument(
        skip(self, envelope),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?envelope.message_name(),
            actor = ?self.name(),
        )
    )]
    fn send_envelope<'a>(
        &'a self,
        envelope: <A as VirtualActor>::Envelope<R>,
    ) -> EnvelopeSendFuture<'a>
    where
        Self: 'a,
    {
        let fut = async move {
            let message_name = envelope.message_name();
            let request_ctx = envelope.request_context();
            let handle = self.get_actor_handle(
                message_name.clone(),
                request_ctx,
            )
            .await?;

            let message_name = envelope.message_name();

            handle.send(envelope).await.map_err(|err| {
                ActorAddressError::from_send_err::<A>(&self.id, &message_name, err.error)
            })?;
            Result::<(), ActorAddressError>::Ok(())
        };

        let fut = async move { Some(fut.await) };
        EnvelopeSendFuture::new(fut)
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
    #[tracing::instrument(
        skip(self, msg),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?M::name(),
            actor = ?self.name(),
        )
    )]
    pub async fn dispatch_local<M>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.get_actor_handle(
            M::name(),
            &msg.request_context,
        )
        .await?;
        // reassign the span to the message
        let message = MessageContext {
            message: msg.message,
            request_context: RequestContext { 
                request_span: tracing::span::Span::current(), 
                request_cancellation_token: msg.request_context.request_cancellation_token, 
            },
        };
        handle.dispatch_message(message).await.map_err(|err| {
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
    #[tracing::instrument(
        skip(self, msg),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?M::name(),
            actor = ?self.name(),
        )
    )]
    pub async fn send_local<M>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.get_actor_handle(
            M::name(),
            &msg.request_context,
        )
        .await?;
        // reassign the span to the message
        let message = MessageContext {
            message: msg.message,
            request_context: RequestContext { 
                request_span: tracing::span::Span::current(), 
                request_cancellation_token: msg.request_context.request_cancellation_token, 
            },
        };
        let res = handle.send_message(message).await;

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
    #[tracing::instrument(
        skip(self, message_name, request_ctx),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?message_name,
            actor = ?self.name(),
        )
    )]
    async fn get_actor_handle(
       &self,
        message_name: MessageName,
        request_ctx: &RequestContext<R>,
    ) -> Result<ActorHandle<R, A>, ActorAddressError> {
        if let Some(handle) = self.weak_handle.upgrade() {
            return Ok(handle);
        }
        // actor handle is dropped, need to re-create it
        let new_weak = Self::weak_from_reg(&self.id, &message_name, request_ctx, &self.runtime_ctx).await?;
        let (new_weak, handle) =
            Self::upgrade_weak_with_retry(&self.id, new_weak, &message_name, request_ctx, &self.runtime_ctx)
                .await?;

        self.weak_handle.swap(new_weak);

        Ok(handle)
    }

    async fn weak_from_reg(
        id: &A::Id,
        message_name: &MessageName,
        request_ctx: &RequestContext<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorAddressError> {
        runtime_ctx
            .weak_handle::<A>(&id.clone(), &request_ctx.clone())
            .await
            .map_err(|err| ActorAddressError::from_activation_err::<A>(id, message_name, err))
    }

    async fn upgrade_weak_with_retry(
        id: &A::Id,
        weak_handle: WeakActorHandle<R, A>,
        message_name: &MessageName,
        request_ctx: &RequestContext<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<(WeakActorHandle<R, A>, ActorHandle<R, A>), ActorAddressError> {
        if let Some(handle) = weak_handle.upgrade() {
            return Ok((weak_handle, handle));
        }
        // actor handle is dropped, need to re-create it
        let new_weak = Self::weak_from_reg(id, message_name, request_ctx, runtime_ctx).await?;
        let Some(handle) = new_weak.upgrade() else {
            return Err(ActorAddressError::handle_dropped::<A>(id, message_name));
        };

        Ok((new_weak, handle))
    }

    async fn retry_send<M>(&self, msg: MessageContext<R, M>) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        // get new handle
        let handle = self.get_actor_handle(
            M::name(),
            &msg.request_context,
        )
        .await?;
        handle
            .send_message(msg)
            .await
            .map_err(|e| ActorAddressError::from_send_err::<A>(&self.id, &M::name(), e.error))
    }
}
