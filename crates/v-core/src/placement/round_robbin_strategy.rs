use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, registry::ActorActivationError, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::ActorPlacementStrategy;

/// Simple round robbin placement strategy
pub struct RoundRobbinPlacement< A: VirtualActor> {
    list: Vec<Arc<dyn ActorPlacementStrategy< A>>>,
    count: usize,
    next_index: Arc<AtomicUsize>,
}

impl< A: VirtualActor> RoundRobbinPlacement< A> {
    /// Creates new [`RoundRobbinPlacement`]
    #[must_use]
    pub fn new(list: Vec<Arc<dyn ActorPlacementStrategy< A>>>) -> Self {
        let count = list.len();
        Self {
            next_index: Arc::new(AtomicUsize::new(0)),
            list,
            count,
        }
    }
}

impl< A: VirtualActor> ActorPlacementStrategy< A> for RoundRobbinPlacement< A> {
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress< A>, ActorActivationError>>
    where
        Self: 'a,
    {
        let count = self.count;
        let next_index = self
            .next_index
            .fetch_update(Ordering::Acquire, Ordering::Relaxed, |v| {
                if v == count { Some(0) } else { Some(v + 1) }
            });

        let next_index = match next_index {
            Err(v) | Ok(v) => v,
        };

        let strategy = self.list[next_index].clone();
        Box::pin(async move { strategy.activate_actor(id).await })
    }
}
