use crate::{
    context::{ActorRef, MessageContext, RequestContext},
    mailbox::MailboxSenderError,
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
    actor_ref: ActorRef<A>,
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
            actor_ref: ActorRef::default(),
            runtime_ref: runtime_ref.clone(),
        }
    }
}

impl<A> VirtualActorAddress<A> for LocalActorAddress<A>
where
    A: VirtualActor,
{
    fn name(&self) -> Option<ActorName> {
        self.actor_ref.local_actor_name()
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
            match v_verified_core::lifecycle::decide_retry(
                reason.into(),
                actor_ref.lifecycle_state(),
            ) {
                v_verified_core::lifecycle::RetryAction::WaitForFinishThenRetry => {
                    actor_ref.wait_for_finish().await;
                }
                v_verified_core::lifecycle::RetryAction::RetryImmediately => {}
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
        let mut machine = v_verified_core::address_retry::RefAcquireMachine::new();
        let mut current_ref = self.actor_ref.clone();

        loop {
            let step = machine.step(current_ref.is_terminal());
            machine = step.machine;

            match step.effect {
                v_verified_core::address_retry::RefAcquireEffect::UseRef { update_cache } => {
                    if update_cache {
                        self.actor_ref.swap(current_ref);
                        return Ok(self.actor_ref.clone());
                    }
                    return Ok(current_ref);
                }
                v_verified_core::address_retry::RefAcquireEffect::FetchFromRegistry => {
                    current_ref = Self::ref_from_reg(
                        &self.id,
                        &message_name,
                        request_ctx,
                        &self.runtime_ref,
                    )
                    .await?;
                }
                v_verified_core::address_retry::RefAcquireEffect::FailHandleDropped => {
                    return Err(ActorAddressError::handle_dropped::<A>(
                        &self.id,
                        &message_name,
                        current_ref.local_actor_name(),
                    ));
                }
            }
        }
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
