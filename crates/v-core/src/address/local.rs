use crate::{
    context::{ActorRef, MessageContext, RequestContext, SwapActorRef},
    mailbox::{ActorStoppedReasons, MailboxSenderError},
    message::{FromMessage, Message, MessageEnvelope, MessageName},
    runtime::RuntimeRef,
    utils::ErrWithData,
    virtual_actor::{
        ActorName, EnvelopeSendFuture, MessageSendError, VirtualActor, VirtualActorAddress,
    },
};

use crate::virtual_actor::ActorAddressError;

/// [`Actor`] address
pub struct LocalActorAddress<A>
where
    A: VirtualActor,
{
    id: A::Id,
    weak_handle: SwapActorRef<A>,
    runtime_ref: RuntimeRef,
}

impl<A> LocalActorAddress<A>
where
    A: VirtualActor,
{
    /// Creates a new actor address.
    pub fn new(id: &A::Id, runtime_ref: &RuntimeRef) -> Self {
        Self {
            id: id.clone(),
            weak_handle: SwapActorRef::default(),
            runtime_ref: runtime_ref.clone(),
        }
    }
}

impl<A> VirtualActorAddress<A> for LocalActorAddress<A>
where
    A: VirtualActor,
{
    fn name(&self) -> Option<ActorName> {
        self.weak_handle.local_actor_name()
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
        envelope: <A as VirtualActor>::Envelope,
    ) -> EnvelopeSendFuture<'a>
    where
        Self: 'a,
    {
        let fut = async move {
            let message_name = envelope.message_name();
            let request_ctx = envelope.request_context();
            let actor_ref = self
                .get_actor_ref(message_name.clone(), request_ctx)
                .await?;

            let message_name = envelope.message_name();

            actor_ref.send(envelope).await.map_err(|err| {
                ActorAddressError::from_local_err::<A>(
                    &self.id,
                    &message_name,
                    self.name(),
                    err.error,
                )
            })?;
            Result::<(), ActorAddressError>::Ok(())
        };

        let fut = async move { Some(fut.await) };
        EnvelopeSendFuture::new(fut)
    }
}

impl<A> LocalActorAddress<A>
where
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
    pub async fn dispatch_local<M>(&self, msg: MessageContext<M>) -> Result<(), ActorAddressError>
    where
        A::Envelope: FromMessage<M>,
        M: Message,
    {
        let actor_ref = self.get_actor_ref(M::name(), &msg.request_context).await?;
        // reassign the span to the message
        let message = MessageContext {
            message: msg.message,
            request_context: RequestContext {
                request_span: tracing::span::Span::current(),
                request_cancellation_token: msg.request_context.request_cancellation_token,
            },
        };
        actor_ref.dispatch_message(message).await.map_err(|err| {
            ActorAddressError::from_local_err::<A>(&self.id, &M::name(), self.name(), err.error)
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
        msg: MessageContext<M>,
    ) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope: FromMessage<M>,
        M: Message,
    {
        println!(
            "Send local to actor [{:?}]{} ref message: {}",
            self.id,
            A::name(),
            M::name()
        );
        let actor_ref = self.get_actor_ref(M::name(), &msg.request_context).await?;
        // reassign the span to the message
        let message = MessageContext {
            message: msg.message,
            request_context: RequestContext {
                request_span: tracing::span::Span::current(),
                request_cancellation_token: msg.request_context.request_cancellation_token,
            },
        };
        let res = actor_ref.send_message(message).await;

        match res {
            Ok(res) => Ok(res),
            Err(e) => self.handle_error(e, actor_ref).await,
        }
    }

    async fn handle_error<M>(
        &self,
        err: ErrWithData<MessageContext<M>, MessageSendError>,
        actor_ref: ActorRef<A>,
    ) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope: FromMessage<M>,
        M: Message,
    {
        if let (
            Some(msg),
            MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(reason)),
        ) = (err.data, &err.error)
        {
            // if the actor is gracefully stopped, we need to wait for it to finish
            if reason == &ActorStoppedReasons::GracefulCancellationRequested
                && !actor_ref.is_terminal()
            {
                actor_ref.wait_for_finish().await;
            }
            return self.retry_send(msg).await;
        }

        Err(ActorAddressError::from_local_err::<A>(
            &self.id,
            &M::name(),
            self.name(),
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
    async fn get_actor_ref(
        &self,
        message_name: MessageName,
        request_ctx: &RequestContext,
    ) -> Result<ActorRef<A>, ActorAddressError> {
        println!(
            "Getting actor [{:?}]{} ref for message: {}",
            self.id,
            A::name(),
            message_name
        );
        if let Some(actor_ref) = self.weak_handle.current() {
            return Ok(actor_ref);
        }
        println!(
            "Actor [{:?}]{} getting a new one from registry",
            self.id,
            A::name()
        );
        // actor handle is dropped, need to re-create it
        let new_ref =
            Self::ref_from_reg(&self.id, &message_name, request_ctx, &self.runtime_ref).await?;
        let new_ref = Self::check_ref_with_retry(
            &self.id,
            new_ref,
            &message_name,
            request_ctx,
            &self.runtime_ref,
        )
        .await?;

        let new_ref = self.weak_handle.swap(new_ref);
        println!("Actor [{:?}]{} ref swapped", &self.id, A::name());

        Ok(new_ref)
    }

    async fn ref_from_reg(
        id: &A::Id,
        message_name: &MessageName,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ActorRef<A>, ActorAddressError> {
        runtime_ref
            .weak_handle::<A>(&id.clone(), &request_ctx.clone())
            .await
            .map_err(|err| ActorAddressError::from_activation_err::<A>(id, message_name, err))
    }

    async fn check_ref_with_retry(
        id: &A::Id,
        actor_ref: ActorRef<A>,
        message_name: &MessageName,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ActorRef<A>, ActorAddressError> {
        if !actor_ref.is_terminal() {
            return Ok(actor_ref);
        }
        // actor handle is dropped, need to re-create it
        let new_weak = Self::ref_from_reg(id, message_name, request_ctx, runtime_ref).await?;
        if actor_ref.is_terminal() {
            return Err(ActorAddressError::handle_dropped::<A>(
                id,
                message_name,
                new_weak.local_actor_name(),
            ));
        }

        Ok(new_weak)
    }

    async fn retry_send<M>(&self, msg: MessageContext<M>) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope: FromMessage<M>,
        M: Message,
    {
        // get new ref
        let actor_ref = self.get_actor_ref(M::name(), &msg.request_context).await?;
        actor_ref.send_message(msg).await.map_err(|e| {
            ActorAddressError::from_local_err::<A>(&self.id, &M::name(), self.name(), e.error)
        })
    }
}
