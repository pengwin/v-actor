use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use scc::HashMap;
use tokio::sync::Notify;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
};

use super::TestActor;

#[derive(Default)]
pub struct ActorCounters {
    pub created_counter: Arc<AtomicU8>,
    pub drop_counter: Arc<AtomicU8>,
}

#[derive(Clone)]
pub struct TestActorFactory {
    pub counters: Arc<HashMap<u8, Arc<ActorCounters>>>,
    pub drop_notifies: Arc<HashMap<u8, Arc<Notify>>>,
}

impl Default for TestActorFactory {
    fn default() -> Self {
        Self {
            counters: Arc::new(HashMap::new()),
            drop_notifies: Arc::new(HashMap::new()),
        }
    }
}

impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        _: &Context<R>,
    ) -> Result<Self::Actor, ActorFactoryError> {
        let counters = self.counters.entry(id).or_default();
        let drop_notify = self
            .drop_notifies
            .entry(id)
            .and_modify(|n| {
                *n = Arc::new(Notify::new());
            })
            .or_default()
            .clone();

        counters.created_counter.fetch_add(1, Ordering::Relaxed);

        Ok(TestActor::new(
            id,
            counters.drop_counter.clone(),
            drop_notify,
        ))
    }
}
