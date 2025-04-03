use v_async_runtime::{AsyncRuntime, RuntimeLocalTaskHandle};

use crate::{
    actor_runner::{ActorRunnerError, runner_trait::VirtualActorRunner},
    message::Message,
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
    type Result = RuntimeLocalTaskHandle<R, Result<(), ActorRunnerError>>;

    fn name() -> crate::message::MessageName {
        stringify!(SpawnActorMessage)
    }
}
