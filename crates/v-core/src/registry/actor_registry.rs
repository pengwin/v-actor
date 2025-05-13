use std::{sync::Arc, time::Duration};

use scc::HashMap as SccHashMap;

use v_async_runtime::{AsyncRuntime, OnceCellAsync};

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    utils::TasksLocalSet,
    virtual_actor::VirtualActor, DefaultRuntime,
};

use super::ActorActivationError;

#[allow(type_alias_bounds)]
type ArcCell<T> = Arc<<DefaultRuntime as AsyncRuntime>::OnceCellAsync<T>>;

#[allow(type_alias_bounds)]
type ArcCellHandler<A> = ArcCell<R, ActorHandle<R, A>>;

pub struct ActorRegistry<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    actors: SccHashMap<A::Id, ArcCellHandler<R, A>>,
}

impl<R, A> ActorRegistry<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    pub fn new() -> Self {
        Self {
            actors: SccHashMap::new(),
        }
    }

    pub async fn get_or_init<F, Fut>(
        &self,
        id: &A::Id,
        activator: F,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError>
    where
        F: FnOnce(A::Id) -> Fut + Send,
        Fut: Future<Output = Result<ActorHandle<R, A>, ActorActivationError>> + Send,
    {
        let result = self.get(id);
        if let Some(handle) = result {
            return Ok(handle);
        }
        let id = id.clone();
        let cell = self.get_or_create_cell(&id);
        let handle = cell
            .get_or_try_init(async move || activator(id).await)
            .await?;
        let res = handle.downgrade();
        Ok(res)
    }

    fn get_or_create_cell(&self, id: &A::Id) -> ArcCellHandler<R, A> {
        let cell = self
            .actors
            .entry(id.clone())
            .and_modify(|cell| {
                if let Some(handle) = cell.get() {
                    if handle.is_finished() {
                        // If the actor is finished, we need to replace the cell
                        *cell = ArcCellHandler::<R, A>::default();
                    }
                }
            })
            .or_default();
        cell.clone()
    }

    #[allow(clippy::significant_drop_tightening)]
    fn get(&self, id: &A::Id) -> Option<WeakActorHandle<R, A>> {
        let cell = self.actors.get(id)?;
        let handle = cell.as_ref().get()?;
        if handle.is_finished() {
            return None;
        }

        Some(handle.downgrade())
    }

    pub fn remove_if_stopped(&self, id: &A::Id) -> Option<ActorHandle<R, A>> {
        let (_, arc) = self.actors.remove_if(id, |a| {
            let Some(handle) = a.get() else {
                return true;
            };
            handle.is_finished()
        })?;
        let mut cell = Arc::<_>::into_inner(arc)?;
        let handle = cell.take()?;
        Some(handle)
    }

    pub fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet<R>) {
        let Some(mut next_entry) = self.actors.first_entry() else {
            return;
        };
        add_graceful_shutdown(next_entry.clone(), waiters);
        while let Some(entry) = next_entry.next() {
            add_graceful_shutdown(entry.clone(), waiters);
            next_entry = entry;
        }
    }

    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet<R>, timeout: Duration) {
        let Some(mut next_entry) = self.actors.first_entry() else {
            return;
        };
        add_wait_shutdown(next_entry.clone(), waiters, timeout);
        while let Some(entry) = next_entry.next() {
            add_wait_shutdown(entry.clone(), waiters, timeout);
            next_entry = entry;
        }
    }
}

fn add_wait_shutdown<R: AsyncRuntime, A: VirtualActor>(
    cell: ArcCellHandler<R, A>,
    waiters: &mut TasksLocalSet<R>,
    timeout: Duration,
) {
    let fut = async move {
        if let Some(handle) = cell.get() {
            return handle.wait_shutdown(timeout).await;
        }
        true
    };
    waiters.add_fut(fut);
}

fn add_graceful_shutdown<R: AsyncRuntime, A: VirtualActor>(
    cell: ArcCellHandler<R, A>,
    waiters: &mut TasksLocalSet<R>,
) {
    let fut = async move {
        if let Some(handle) = cell.get() {
            handle.shutdown_gracefully(true).await;
        }
        true
    };
    waiters.add_fut(fut);
}
