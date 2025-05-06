use std::fmt::Debug;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::ActorTaskJoinHandle,
    actor_runner::runner_trait::VirtualActorRunner,
    message::{Message, MessageName},
    virtual_actor::{ActorName, VirtualActor},
};

pub struct SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    pub(super) actor_name: ActorName,
    pub(super) runner: Box<dyn VirtualActorRunner<R>>,
}

impl<R> SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    pub fn new<A: VirtualActor>(runner: Box<dyn VirtualActorRunner<R>>) -> Self {
        Self {
            actor_name: A::name(),
            runner,
        }
    }
}

impl<R> Message for SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    type Result = ActorTaskJoinHandle<R>;

    fn name() -> crate::message::MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(SpawnActorMessage)));
        MESSAGE_NAME.clone()
    }
}

impl<R> Debug for SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpawnActorMessage")
            .field("actor_name", &self.actor_name)
            .finish_non_exhaustive()
    }
}
