use v_async_runtime::AsyncRuntime;

use crate::{
    message::{FromMessage, Message},
    virtual_actor::ActorAddressError,
};

use super::{ActorName, VirtualActor};

/// Trait for [`VirtualActor`] address
pub trait VirtualActorAddress<R: AsyncRuntime, A: VirtualActor>: Send + Sync {
    /// Returns the actor name.
    fn name(&self) -> Option<ActorName>;

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    fn dispatch<M>(&self, msg: M) -> impl Future<Output = Result<(), ActorAddressError>> + Send
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static;

    /// Sends a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    fn send<M>(&self, msg: M) -> impl Future<Output = Result<M::Result, ActorAddressError>> + Send
    where
        A::Envelope<R>: FromMessage<R, M>,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned;
}
