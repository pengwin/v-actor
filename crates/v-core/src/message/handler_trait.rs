use std::future::Future;

use crate::message::FromMessage;
use crate::message::HandleBy;
use crate::message::Message;
use crate::context::ActorContext;
use v_async_runtime::AsyncRuntime;

use crate::actor::Actor;
use crate::virtual_actor::VirtualActor;

/// Trait for message handler.
pub trait MessageHandler<R: AsyncRuntime, M: Message>: Actor<R>
where
    <<Self as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>:
        FromMessage<R, M> + HandleBy<R, Self>,
{
    /// Handles the message.
    fn handle(&mut self, message: M, ctx: &ActorContext<R>) -> impl Future<Output = M::Result>;
}
