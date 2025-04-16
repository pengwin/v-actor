use std::sync::{Arc, atomic::AtomicU8};

use dashmap::DashMap;
use tokio::sync::Notify;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::ActorContext,
};

use super::TestActor;

#[derive(Clone)]
pub struct TestActorFactory {
    pub drop_counters: Arc<DashMap<u8, Arc<AtomicU8>>>,
    pub drop_notifies: Arc<DashMap<u8, Arc<Notify>>>,
}

impl Default for TestActorFactory {
    fn default() -> Self {
        Self {
            drop_counters: Arc::new(DashMap::new()),
            drop_notifies: Arc::new(DashMap::new()),
        }
    }
}

impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        _: &ActorContext<R>,
    ) -> Result<Self::Actor, ActorFactoryError> {
        let drop_counter = self.drop_counters.entry(id).or_default().clone();
        let drop_notify = self
            .drop_notifies
            .entry(id)
            .and_modify(|n| {
                *n = Arc::new(Notify::new());
            })
            .or_default()
            .clone();

        Ok(TestActor::new(id, drop_counter, drop_notify))
    }
}
