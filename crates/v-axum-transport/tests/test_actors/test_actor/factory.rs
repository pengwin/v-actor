use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::ActorExecutionContext,
};

use super::TestActor;

#[derive(Clone, Default)]
pub struct TestActorFactory;

impl ActorFactory for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &ActorExecutionContext,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(Self::Actor::new(id))
    }
}
