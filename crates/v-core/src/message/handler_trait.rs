use std::future::Future;

use crate::message::FromMessage;
use crate::message::HandleBy;
use crate::message::Message;
use v_core_runtime::Runtime;

use crate::actor::Actor;
use crate::virtual_actor::VirtualActor;

/// Trait for message handler.
pub trait MessageHandler<R: Runtime, M: Message>: Actor<R>
where
    <<Self as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>:
        FromMessage<R, M> + HandleBy<R, Self>,
{
    /// Handles the message.
    fn handle(&mut self, message: M) -> impl Future<Output = M::Result>;
}
