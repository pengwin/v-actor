use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    context::MessageContext,
    message::{EnvelopeTuple, FromMessage, Message},
    utils::Promise,
    virtual_actor::{ActorAddressError, ActorName, VirtualActor, VirtualActorAddress},
};

/// Actor address.
pub struct ActorAddress< A: VirtualActor> {
    inner: Arc<dyn VirtualActorAddress< A>>,
}

impl< A: VirtualActor> ActorAddress< A> {
    /// Creates a new actor address.
    pub fn new<V: VirtualActorAddress< A> + 'static>(addr: V) -> Self {
        Self {
            inner: Arc::new(addr),
        }
    }

    /// Returns the actor name.
    #[must_use]
    pub fn name(&self) -> Option<ActorName> {
        self.inner.name()
    }

    /// Returns the actor ID
    #[must_use]
    pub fn id(&self) -> &A::Id {
        self.inner.id()
    }

    /// Send a message to the actor.
    ///
    /// # Errors
    ///
    /// Returns an `ActorAddressError` if the message could not be sent to remote server.
    pub async fn send<M>(
        &self,
        message: MessageContext< M>,
    ) -> Result<M::Result, ActorAddressError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage< M>,
    {
        let (tx, rx) = Promise::new();
        let tuple: EnvelopeTuple< M> = (message, Some(tx.into()));
        self.inner
            .send_envelope(tuple.into())
            .await
            .ok_or_else(|| ActorAddressError::from_not_supported::<A>(self.id(), &M::name()))??;

        let result = rx
            .wait()
            .await
            .map_err(|e| ActorAddressError::from_promise_error::<A, M>(self.id(), e))?
            .map_err(|err| {
                ActorAddressError::from_message_processing_error::<A, M>(self.id(), err)
            })?;
        Ok(result)
    }

    /// Dispatch a message to the transport
    ///
    /// # Errors
    ///
    /// Returns an `ActorAddressError` if the message could not be sent to remote server.
    pub async fn dispatch<M>(&self, message: MessageContext< M>) -> Result<(), ActorAddressError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        A::Envelope: FromMessage< M>,
    {
        let tuple: EnvelopeTuple< M> = (message, None);
        self.inner
            .send_envelope(tuple.into())
            .await
            .ok_or_else(|| ActorAddressError::from_not_supported::<A>(self.id(), &M::name()))??;

        Ok(())
    }
}
