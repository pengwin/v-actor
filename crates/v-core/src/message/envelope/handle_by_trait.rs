use std::future::Future;

use v_async_runtime::AsyncRuntime;

use crate::actor::Actor;
use crate::context::ActorContext;
use crate::message::{MessageHandler, MessageProcessingError};
use crate::virtual_actor::VirtualActor;

use super::{DefaultEnvelope, MessageEnvelope};

/// Trait for handling messages in an actor.
pub trait HandleBy<R, LA>: MessageEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    /// Handle the message by the local actor.
    /// this method required to decouple the envelope and message handling from the actual actor.
    fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R, LA::VirtualActor>,
    ) -> impl Future<Output = Result<(), MessageProcessingError>>;
}

impl<R, LA> HandleBy<R, LA> for DefaultEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, ()>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R, LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        actor.handle_with_response((), self.0.1, ctx).await
    }
}
