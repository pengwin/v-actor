use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    runtime::RuntimeRef,
};

use super::TestActor;

#[derive(Clone, Default)]
pub struct TestActorFactory;

impl ActorFactory for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &RuntimeRef,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(Self::Actor::new(id))
    }
}
