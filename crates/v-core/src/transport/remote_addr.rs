use v_async_runtime::AsyncRuntime;

use crate::{
    message::{EnvelopeTuple, FromMessage, Message, MessageProcessingError},
    virtual_actor::{ActorAddressError, MessageSendError, VirtualActor, VirtualActorAddress},
};

/// Trait for sending messages to remote actors
pub trait RemoteActorAddr<R: AsyncRuntime, A: VirtualActor>: VirtualActorAddress<R, A> {
    /// Send a message to the transport
    ///
    /// # Errors
    ///
    /// Returns an `ActorAddressError` if the message could not be sent to remote server.
    #[allow(clippy::result_large_err)]
    fn send<M>(
        &self,
        message: M,
    ) -> impl Future<Output = Result<M::Result, ActorAddressError>> + Send
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<R>: FromMessage<R, M>;

    /// Dispatch a message to the transport
    ///
    /// # Errors
    ///
    /// Returns an `ActorAddressError` if the message could not be sent to remote server.
    #[allow(clippy::result_large_err)]
    fn dispatch<M>(&self, message: M) -> impl Future<Output = Result<(), ActorAddressError>> + Send
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        A::Envelope<R>: FromMessage<R, M>;

    /// Sends [`EnvelopeTuple`] to the transport
    fn send_tuple<M>(
        &self,
        tuple: EnvelopeTuple<R, M>,
    ) -> impl Future<Output = Result<(), ActorAddressError>> + Send
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<R>: FromMessage<R, M>,
    {
        async {
            match tuple {
                (msg, Some(rx)) => {
                    let result = self.send(msg).await;
                    let result: Response<M> = map_response::<M>(result)?;
                    rx.respond(result).map_err(|e| {
                        ActorAddressError::from_responder_error::<A, M>(self.id(), e)
                    })?;
                    Result::<(), ActorAddressError>::Ok(())
                }
                (msg, None) => {
                    self.dispatch(msg).await?;
                    Result::<(), ActorAddressError>::Ok(())
                }
            }
        }
    }
}

type Response<M> = Result<<M as Message>::Result, MessageProcessingError>;

type ResultResponse<M> = Result<Response<M>, ActorAddressError>;

#[allow(clippy::result_large_err)]
fn map_response<M: Message>(res: Result<M::Result, ActorAddressError>) -> ResultResponse<M> {
    match res {
        Ok(res) => Ok(Ok(res)),
        Err(ActorAddressError::SendError {
            actor: _,
            message: _,
            actor_id: _,
            error: MessageSendError::MessageProcessingError(e),
        }) => Ok(Err(e)),
        Err(e) => Err(e),
    }
}
