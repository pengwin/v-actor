use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    runtime::RuntimeRef,
};

use crate::actors::test_actor::TestVirtualActor;

use super::TestActor;

#[derive(Debug, serde::Serialize, serde::Deserialize, thiserror::Error)]
#[error("TestFactoryError: {details}")]
pub struct TestFactoryError {
    pub details: String,
}

#[derive(Clone)]
pub struct TestActorFactory;

impl ActorFactory for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &RuntimeRef,
    ) -> Result<Self::Actor, ActorFactoryError> {
        if id == TestVirtualActor::id_with_error() {
            let err = TestFactoryError {
                details: "Cannot create TestActor with id 255".to_string(),
            };
            return Err(ActorFactoryError::from_error(&err));
        }
        Ok(TestActor::new(id))
    }
}
