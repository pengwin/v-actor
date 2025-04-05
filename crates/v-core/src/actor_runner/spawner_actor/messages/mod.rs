use v_async_runtime::AsyncRuntime;

use crate::{
    actor_runner::runner_trait::VirtualActorRunner, message::Message,
    virtual_actor::ActorTaskJoinHandle,
};

pub struct SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    pub(super) runner: Box<dyn VirtualActorRunner<R>>,
}

impl<R> SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    pub fn new(runner: Box<dyn VirtualActorRunner<R>>) -> Self {
        Self { runner }
    }
}

impl<R> Message for SpawnActorMessage<R>
where
    R: AsyncRuntime,
{
    type Result = ActorTaskJoinHandle<R>;

    fn name() -> crate::message::MessageName {
        stringify!(SpawnActorMessage)
    }
}
