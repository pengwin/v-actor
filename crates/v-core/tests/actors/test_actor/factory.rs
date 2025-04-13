use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorId},
    context::ActorContext,
};

use super::TestActor;

#[derive(Clone)]
pub struct TestActorFactory;

impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
    type Actor = TestActor;

    async fn create(&self, id: ActorId<R, Self::Actor>, _: &ActorContext<R>) -> Self::Actor {
        TestActor::new(id)
    }
}
