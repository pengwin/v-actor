use std::future::Future;

use v_async_runtime::AsyncRuntime;

use crate::actor::Actor;
use crate::context::ActorContext;
use crate::message::MessageProcessingError;
use crate::virtual_actor::VirtualActor;

use super::MessageEnvelope;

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
