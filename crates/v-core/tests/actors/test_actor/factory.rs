use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::ActorExecutionContext,
};

use super::TestActor;

#[derive(Clone)]
pub struct TestActorFactory;

impl ActorFactory for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &ActorExecutionContext,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(TestActor::new(id))
    }
}
