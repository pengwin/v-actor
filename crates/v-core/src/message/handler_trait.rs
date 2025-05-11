use std::panic::AssertUnwindSafe;

use crate::context::ActorContext;
use crate::context::MessageContext;
use crate::message::FromMessage;
use crate::message::HandleBy;
use crate::message::Message;
use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use crate::actor::Actor;
use crate::virtual_actor::VirtualActor;

use super::MessageProcessingError;
use super::Responder;

/// Trait for message handler.
pub trait MessageHandler<R: AsyncRuntime, M: Message>: Actor<R>
where
    <<Self as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>:
        FromMessage<R, M> + HandleBy<R, Self>,
{
    /// Handles the message.
    fn handle(
        &mut self,
        message: MessageContext<R, M>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) -> impl Future<Output = M::Result>;

    /// Handles the message and sends the response back to the sender.
    fn handle_with_response(
        &mut self,
        message: MessageContext<R, M>,
        responder: Option<Responder<R, M>>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) -> impl Future<Output = Result<(), MessageProcessingError>> {
        self.handle_with_response_catch_panic(message, responder, ctx)
    }

    /// Handles the message and sends the response back to the sender.
    /// Catches any panic that occurs during the handling of the message and return `MessageProcessingError::HandlerPanic`.
    fn handle_with_response_catch_panic(
        &mut self,
        message: MessageContext<R, M>,
        responder: Option<Responder<R, M>>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) -> impl Future<Output = Result<(), MessageProcessingError>> {
        async {
            tracing::trace!(
                "Handling message {} for actor {}",
                M::name(),
                <Self as Actor<R>>::name()
            );
            let fut = AssertUnwindSafe(self.handle(message, ctx));
            let res = fut
                .catch_unwind()
                .await
                .map_err(MessageProcessingError::from);
            if let Some(sender) = responder {
                sender.respond(res)?;
            }
            Ok(())
        }
    }
}
