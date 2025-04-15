//! [`VirtualActorAddress`] trait implementation for local actor.

use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    context::{RuntimeContext, WeakActorContext},
    message::{FromMessage, Message, MessageName},
    registry::VirtualActorRegistry,
    utils::BoxedSendFuture,
    virtual_actor::{ActorName, VirtualActor, VirtualActorAddress},
};

use crate::virtual_actor::ActorAddressError;

/// Callback function to be called when the actor is activated.
pub trait OnActorActivationCallback<R: AsyncRuntime>: Send + Sync {
    /// Called when the actor is activated.
    fn call<'async_trait>(
        &'async_trait self,
        weak_ctx: &'async_trait WeakActorContext<R>,
    ) -> BoxedSendFuture<'async_trait, ()>
    where
        Self: 'async_trait;
}

/// Callback wrapper for [`OnActivationCallbackTrait`]
pub type OnActorActivation<R> = Option<Box<dyn OnActorActivationCallback<R>>>;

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
    on_activation: OnActorActivation<R>,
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
        on_activation: OnActorActivation<R>,
    ) -> Self {
        Self {
            id,
            registry: registry.clone(),
            weak_handle: WeakActorHandle::default(),
            runtime_ctx: runtime_ctx.clone(),
            on_activation,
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
        let handle = self.handle(M::name()).await?;
        handle
            .dispatch(msg)
            .await
            .map_err(|err| ActorAddressError::SendError {
                actor: A::name().to_string(),
                message: M::name().to_owned(),
                actor_id: format!("{:?}", self.id),
                error: err,
            })?;
        Ok(())
    }

    async fn send_inner<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message,
    {
        let handle = self.handle(M::name()).await?;
        let res = handle
            .send(msg)
            .await
            .map_err(|err| ActorAddressError::SendError {
                actor: A::name().to_string(),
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
                    actor: A::name().to_string(),
                    message: message_name.to_owned(),
                    actor_id: format!("{:?}", self.id),
                    error: err,
                })?;
            let handle =
                new_weak
                    .upgrade()
                    .ok_or_else(|| ActorAddressError::ActorHandleDropped {
                        actor: A::name().to_string(),
                        message: message_name.to_owned(),
                        actor_id: format!("{:?}", self.id),
                    })?;

            if let Some(on_activation) = self.on_activation.as_ref() {
                if let Some(weak_ctx) = handle.weak_ctx() {
                    on_activation.call(weak_ctx).await;
                }
            }

            let _old_weak = self.weak_handle.swap(new_weak);

            Ok(handle)
        }
    }
}
