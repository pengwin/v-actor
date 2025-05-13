use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
};

use super::TestActor;

#[derive(Clone)]
pub struct TestActorFactory;

impl ActorFactory for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        _: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(TestActor::new(id))
    }
}
