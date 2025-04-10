use v_async_runtime::AsyncRuntime;

use crate::{
    context::RuntimeContext,
    message::{Envelope, FromMessage, Message, MessageName},
    registry::VirtualActorRegistry,
    virtual_actor::{ActorHandle, VirtualActor, WeakActorHandle},
};

use super::error::ActorAddressError;

type ActorEnvelope<R, A> = <A as VirtualActor>::Envelope<R>;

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
        runtime_ctx: &RuntimeContext<R>,
    ) -> Self {
        Self {
            inner: Inner::new(registry, id, runtime_ctx),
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
        envelope: ActorEnvelope<R, A>,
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
        ActorEnvelope<R, A>: FromMessage<R, M>,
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
        ActorEnvelope<R, A>: FromMessage<R, M>,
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
    runtime_ctx: RuntimeContext<R>,
}

impl<R, A> Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    pub fn new(
        registry: &VirtualActorRegistry<R>,
        id: A::Id,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Self {
        Self {
            registry: registry.clone(),
            id,
            weak_handle: WeakActorHandle::default(),
            runtime_ctx: runtime_ctx.clone(),
        }
    }

    pub async fn dispatch_envelope(
        &self,
        envelope: ActorEnvelope<R, A>,
    ) -> Result<(), ActorAddressError> {
        let message_name = envelope.message_name();
        let handle = self.handle(message_name).await?;
        handle
            .dispatch_envelope(envelope)
            .await
            .map_err(|err| ActorAddressError::SendError {
                actor: A::name().to_owned(),
                message: message_name.to_owned(),
                actor_id: format!("{:?}", self.id),
                error: err,
            })?;

        Ok(())
    }

    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        ActorEnvelope<R, A>: FromMessage<R, M>,
    {
        let handle = self.handle(M::name()).await?;
        handle
            .dispatch(msg)
            .await
            .map_err(|err| ActorAddressError::SendError {
                actor: A::name().to_owned(),
                message: M::name().to_owned(),
                actor_id: format!("{:?}", self.id),
                error: err,
            })?;
        Ok(())
    }

    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        ActorEnvelope<R, A>: FromMessage<R, M>,
    {
        let handle = self.handle(M::name()).await?;
        let res = handle
            .send(msg)
            .await
            .map_err(|err| ActorAddressError::SendError {
                actor: A::name().to_owned(),
                message: M::name().to_owned(),
                actor_id: format!("{:?}", self.id),
                error: err,
            })?;
        Ok(res)
    }

    async fn handle(
        &self,
        message_name: MessageName,
    ) -> Result<ActorHandle<R, A>, ActorAddressError> {
        let handle = self.handle_or_from_registry(message_name).await?;
        if handle.is_graceful_stopped() && !handle.is_finished() {
            handle.wait_for_finish().await; // wait previous actor to finish
            return self.handle_or_from_registry(message_name).await;
        }
        Ok(handle)
    }

    async fn handle_or_from_registry(
        &self,
        message_name: MessageName,
    ) -> Result<ActorHandle<R, A>, ActorAddressError> {
        if let Some(handle) = self.weak_handle.upgrade() {
            Ok(handle)
        } else {
            // actor handle is dropped, need to re-create it
            let new_weak = self
                .registry
                .get::<A>(self.id.clone(), &self.runtime_ctx)
                .await
                .map_err(|err| ActorAddressError::ActorActivationError {
                    actor: A::name().to_owned(),
                    message: message_name.to_owned(),
                    actor_id: format!("{:?}", self.id),
                    error: err,
                })?;
            let handle =
                new_weak
                    .upgrade()
                    .ok_or_else(|| ActorAddressError::ActorHandleDropped {
                        actor: A::name().to_owned(),
                        message: message_name.to_owned(),
                        actor_id: format!("{:?}", self.id),
                    })?;
            let _old_weak = self.weak_handle.swap(new_weak);
            Ok(handle)
        }
    }
}
