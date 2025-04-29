use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
};

use super::TestActor;

#[derive(Clone, Default)]
pub struct TestActorFactory;

impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        _: &Context<R>,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(Self::Actor::new(id))
    }
}
