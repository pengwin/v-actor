use std::sync::Arc;

use tokio::sync::Mutex;
use v_async_runtime::AsyncRuntime;
use v_core::{
    context::MessageContext,
    message::{FromMessage, Message, MessageEnvelope},
    transport::RemoteActorAddr,
    virtual_actor::{
        ActorAddressError, ActorName, EnvelopeSendFuture, VirtualActor, VirtualActorAddress,
    },
};

use super::internal_client::AxumServiceClient;

pub struct AxumActorAddr<R: AsyncRuntime, A: VirtualActor> {
    id: A::Id,
    client: Arc<Mutex<AxumServiceClient<R>>>,
}

impl<R: AsyncRuntime, A: VirtualActor> AxumActorAddr<R, A> {
    pub(super) fn new(id: &A::Id, client: &Arc<Mutex<AxumServiceClient<R>>>) -> Self {
        Self {
            id: id.clone(),
            client: client.clone(),
        }
    }

    async fn dispatch_inner<M>(&self, msg: MessageContext<R, M>) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    {
        let result = self
            .client
            .lock()
            .await
            .dispatch::<A, M>(&self.id, msg)
            .await;
        match result {
            Ok(()) => Ok(()),
            Err(e) => Err(ActorAddressError::from_remote_send_err::<A>(
                &self.id,
                &M::name(),
                e.to_string(),
            )),
        }
    }

    async fn send_inner<M>(&self, msg: MessageContext<R, M>) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: v_core::message::FromMessage<R, M>,
        M: v_core::message::Message
            + Send
            + serde::Serialize
            + serde::de::DeserializeOwned
            + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    {
        let result = self.client.lock().await.send::<A, M>(&self.id, msg).await;
        match result {
            Ok(res) => Ok(res),
            Err(e) => Err(ActorAddressError::from_remote_send_err::<A>(
                &self.id,
                &M::name(),
                e.to_string(),
            )),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> RemoteActorAddr<R, A> for AxumActorAddr<R, A> {
    async fn dispatch<M, I>(&self, msg: I) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        I: Into<MessageContext<R, M>>,
    {
        self.dispatch_inner(msg.into()).await
    }

    async fn send<M, I>(&self, msg: I) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        I: Into<MessageContext<R, M>>,
    {
        self.send_inner(msg.into()).await
    }
}

impl<R: AsyncRuntime, A: VirtualActor> VirtualActorAddress<R, A> for AxumActorAddr<R, A> {
    fn name(&self) -> Option<ActorName> {
        Some(A::name())
    }

    fn id(&self) -> &A::Id {
        &self.id
    }

    fn send_envelope<'a>(&'a self, envelope: A::Envelope<R>) -> EnvelopeSendFuture<'a>
    where
        A::Envelope<R>: 'a,
        Self: 'a,
    {
        EnvelopeSendFuture::new(envelope.try_handle_by_remote(self))
    }
}
