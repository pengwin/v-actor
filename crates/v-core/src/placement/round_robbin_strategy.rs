use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use crate::{
    address::ActorAddress, registry::ActorActivationError, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::ActorPlacementStrategy;

/// Simple round robbin placement strategy
pub struct RoundRobbinPlacement<A: VirtualActor> {
    list: Vec<Arc<dyn ActorPlacementStrategy<A>>>,
    count: usize,
    next_index: Arc<AtomicUsize>,
}

impl<A: VirtualActor> RoundRobbinPlacement<A> {
    /// Creates new [`RoundRobbinPlacement`]
    #[must_use]
    pub fn new(list: Vec<Arc<dyn ActorPlacementStrategy<A>>>) -> Self {
        let count = list.len();
        Self {
            next_index: Arc::new(AtomicUsize::new(0)),
            list,
            count,
        }
    }
}

impl<A: VirtualActor> ActorPlacementStrategy<A> for RoundRobbinPlacement<A> {
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress<A>, ActorActivationError>>
    where
        Self: 'a,
    {
        let count = self.count;
        // `try_update` replaces `fetch_update` only since Rust 1.95; keep the old name for the MSRV.
        #[allow(deprecated)]
        let next_index = self
            .next_index
            .fetch_update(Ordering::Acquire, Ordering::Relaxed, |v| {
                v_verified_core::round_robin::step_index(v, count)
            });

        let strategy = next_index
            .ok()
            .and_then(|idx| self.list.get(idx).cloned());
        let Some(strategy) = strategy else {
            return Box::pin(async { Err(ActorActivationError::ExecutorStopped) });
        };

        Box::pin(async move { strategy.activate_actor(id).await })
    }
}
