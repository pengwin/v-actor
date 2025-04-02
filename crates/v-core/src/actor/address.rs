use v_core_runtime::Runtime;

use crate::{
    message::{FromMessage, Message},
    virtual_actor::{ActorHandle, MessageSendError, VirtualActor, WeakActorHandle}, //registry::ActorRegistry,
};

type Envelope<R, A> = <A as VirtualActor>::Envelope<R>;

/// [`Actor`] address
pub struct ActorAddress<R, A>
where
    R: Runtime,
    A: VirtualActor,
{
    inner: Inner<R, A>,
}

impl<R, A> ActorAddress<R, A>
where
    R: Runtime,
    A: VirtualActor,
{
    /// Creates a new actor address.
    pub const fn new(
        /*registry: &ActorRegistry<R>,*/ id: A::Id,
        weak_handle: WeakActorHandle<R, A>,
    ) -> Self {
        Self {
            inner: Inner::new(/*registry,*/ id, weak_handle),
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
    ) -> Result<(), MessageSendError> {
        self.inner.dispatch_envelope(envelope).await
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), MessageSendError>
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
    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.send(msg).await
    }
}

struct Inner<R, A>
where
    R: Runtime,
    A: VirtualActor,
{
    //registry: ActorRegistry<R>,
    id: A::Id,
    weak_handle: WeakActorHandle<R, A>,
}

impl<R, A> Inner<R, A>
where
    R: Runtime,
    A: VirtualActor,
{
    pub const fn new(
        /*registry: &ActorRegistry<R>,*/ id: A::Id,
        weak_handle: WeakActorHandle<R, A>,
    ) -> Self {
        Self {
            //registry: registry.clone(),
            id,
            weak_handle,
        }
    }

    pub async fn dispatch_envelope(
        &self,
        envelope: Envelope<R, A>,
    ) -> Result<(), MessageSendError> {
        let handle = self.handle().await;
        handle.dispatch_envelope(envelope).await
    }

    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let handle = self.handle().await;
        handle.dispatch(msg).await
    }

    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let handle = self.handle().await;
        handle.send(msg).await
    }

    async fn handle(&self) -> ActorHandle<R, A> {
        /*if let Some(handle) = self.weak_handle.upgrade() {
            handle
        } else {
            let new_weak = self.registry.get::<A>(self.id.clone()).await;
            let handle = new_weak.upgrade().unwrap();
            let _old_weak = self.weak_handle.swap(new_weak);
            handle
        }*/
        unimplemented!("Handle actor registry");
    }
}
