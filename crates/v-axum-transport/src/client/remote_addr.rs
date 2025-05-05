use std::sync::Arc;

use tokio::sync::Mutex;
use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{Envelope, FromMessage, Message},
    transport::RemoteActorAddr,
    virtual_actor::{
        ActorAddressError, ActorName, EnvelopeFuture, VirtualActor, VirtualActorAddress,
    },
};

use super::internal_client::AxumServiceClient;

pub struct AxumActorAddr<R: AsyncRuntime, A: VirtualActor> {
    id: A::Id,
    client: Arc<Mutex<AxumServiceClient<R>>>,
}

impl<R: AsyncRuntime, A: VirtualActor> Clone for AxumActorAddr<R, A> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            client: Arc::clone(&self.client),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> AxumActorAddr<R, A> {
    pub(super) fn new(id: &A::Id, client: &Arc<Mutex<AxumServiceClient<R>>>) -> Self {
        Self {
            id: id.clone(),
            client: client.clone(),
        }
    }

    async fn dispatch_inner<M>(&self, msg: M) -> Result<(), ActorAddressError>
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
            Err(e) => Err(ActorAddressError::RemoteSendError {
                actor: A::name().to_string(),
                message: M::name().to_string(),
                actor_id: format!("{:?}", &self.id),
                error: e.to_string(),
            }),
        }
    }

    async fn send_inner<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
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
            Err(e) => Err(ActorAddressError::RemoteSendError {
                actor: A::name().to_string(),
                message: M::name().to_string(),
                actor_id: format!("{:?}", &self.id),
                error: e.to_string(),
            }),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> RemoteActorAddr<R, A> for AxumActorAddr<R, A> {
    async fn dispatch<M>(&self, msg: M) -> Result<(), ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    {
        self.dispatch_inner(msg).await
    }

    async fn send<M>(&self, msg: M) -> Result<M::Result, ActorAddressError>
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    {
        self.send_inner(msg).await
    }
}

impl<R: AsyncRuntime, A: VirtualActor> VirtualActorAddress<R, A> for AxumActorAddr<R, A> {
    fn name(&self) -> Option<ActorName> {
        Some(A::name())
    }

    fn id(&self) -> &A::Id {
        &self.id
    }

    fn send_envelope<'a>(&'a self, envelope: A::Envelope<R>) -> EnvelopeFuture<'a, R, A>
    where
        A::Envelope<R>: 'a,
    {
        EnvelopeFuture::new(envelope.try_handle_by_remote(self))
    }
}
