use v_verified_core::address_retry::{
    DeliveryEffect, DeliveryError, LocalDeliveryMachine, RefAcquireEffect, RefAcquireMachine,
};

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
            self.deliver_with_retry(
                message_name,
                envelope,
                MessageEnvelope::request_context,
                async |actor_ref: &ActorRef<A>, env| actor_ref.send(env).await,
            )
            .await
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
        let message = MessageContext {
            message: msg.message,
            request_context: RequestContext {
                request_span: tracing::span::Span::current(),
                request_cancellation_token: msg.request_context.request_cancellation_token,
            },
        };

        self.deliver_with_retry(
            M::name(),
            message,
            |ctx| &ctx.request_context,
            async |actor_ref: &ActorRef<A>, msg| actor_ref.dispatch_message(msg).await,
        )
        .await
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
        let message = MessageContext {
            message: msg.message,
            request_context: RequestContext {
                request_span: tracing::span::Span::current(),
                request_cancellation_token: msg.request_context.request_cancellation_token,
            },
        };

        self.deliver_with_retry(
            M::name(),
            message,
            |ctx| &ctx.request_context,
            async |actor_ref: &ActorRef<A>, msg| actor_ref.send_message(msg).await,
        )
        .await
    }

    async fn deliver_with_retry<Payload, Out, ReqCtx, SendFn>(
        &self,
        message_name: MessageName,
        mut payload: Payload,
        request_ctx: ReqCtx,
        mut send: SendFn,
    ) -> Result<Out, ActorAddressError>
    where
        ReqCtx: Fn(&Payload) -> &RequestContext,
        SendFn: AsyncFnMut(
            &ActorRef<A>,
            Payload,
        ) -> Result<Out, ErrWithData<Payload, MessageSendError>>,
    {
        let mut machine = LocalDeliveryMachine::new();

        loop {
            self.get_actor_ref(message_name.clone(), request_ctx(&payload))
                .await?;
            let actor_ref = &self.actor_ref;

            match send(actor_ref, payload).await {
                Ok(out) => return Ok(out),
                Err(err) => {
                    payload = self
                        .handle_delivery_error(&mut machine, actor_ref, &message_name, err)
                        .await?;
                }
            }
        }
    }

    async fn handle_delivery_error<Payload>(
        &self,
        machine: &mut LocalDeliveryMachine,
        actor_ref: &ActorRef<A>,
        message_name: &MessageName,
        err: ErrWithData<Payload, MessageSendError>,
    ) -> Result<Payload, ActorAddressError> {
        let delivery_err = Self::classify_delivery_error(&err);
        let step = machine.on_error(delivery_err, actor_ref.lifecycle_state());
        *machine = step.machine;

        match (step.effect, err.data) {
            (DeliveryEffect::WaitForFinishThenRetry, Some(recovered)) => {
                actor_ref.wait_for_finish().await;
                Ok(recovered)
            }
            (DeliveryEffect::RetryImmediately, Some(recovered)) => Ok(recovered),
            _ => Err(ActorAddressError::from_local_err::<A>(
                &self.id,
                message_name,
                self.name(),
                err.error,
            )),
        }
    }

    fn classify_delivery_error<T>(err: &ErrWithData<T, MessageSendError>) -> DeliveryError {
        if let MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(reason)) =
            &err.error
        {
            DeliveryError::RetryableStopped {
                reason: reason.into(),
                has_payload: err.data.is_some(),
            }
        } else {
            DeliveryError::NonRetryable
        }
    }

    /// Makes the cached actor handle a live one, from the registry if the cached one is dropped.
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
    ) -> Result<(), ActorAddressError> {
        let mut machine = RefAcquireMachine::new();
        // `None` while the cached reference is the one inspected: the common case clones
        // nothing, since clones of the reference all touch one shared counter.
        let mut fetched: Option<ActorRef<A>> = None;

        loop {
            let current_ref = fetched.as_ref().unwrap_or(&self.actor_ref);
            let step = machine.step(current_ref.is_terminal());
            machine = step.machine;

            match step.effect {
                RefAcquireEffect::UseRef { update_cache } => {
                    // Clones of the cache share its slot, so the cached reference is what
                    // the caller uses; a fetched one is put there first.
                    if let Some(fetched) = fetched.filter(|_| update_cache) {
                        self.actor_ref.swap(fetched);
                    }
                    return Ok(());
                }
                RefAcquireEffect::FetchFromRegistry => {
                    fetched = Some(
                        Self::ref_from_reg(&self.id, &message_name, request_ctx, &self.runtime_ref)
                            .await?,
                    );
                }
                RefAcquireEffect::FailHandleDropped => {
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
}
