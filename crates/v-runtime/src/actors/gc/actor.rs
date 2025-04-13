use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chrono::Utc;
use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor, context::ActorContext, message::MessageHandler, registry::VirtualActorRegistry,
    virtual_actor::VirtualActor,
};

use super::{
    actor_stats::ActorStats,
    factory::GcActorFactory,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
    virtual_actor::GcVirtualActor,
};

/// Actor that handles garbage collection of virtual actors.
pub struct GcActor<R: AsyncRuntime, A: VirtualActor> {
    collection_started: bool,
    gc_period: Duration,
    actor_registry: VirtualActorRegistry<R>,
    actors: HashMap<A::Id, ActorStats<R>>,
}

impl<R: AsyncRuntime, A: VirtualActor> GcActor<R, A> {
    pub(crate) fn new(actor_registry: &VirtualActorRegistry<R>, gc_period: Duration) -> Self {
        Self {
            gc_period,
            collection_started: false,
            actor_registry: actor_registry.clone(),
            actors: HashMap::new(),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> Actor<R> for GcActor<R, A> {
    type VirtualActor = GcVirtualActor<A>;

    type Factory = GcActorFactory<R, A>;

    fn name() -> v_core::virtual_actor::ActorName {
        format!("GcActor<{}>", A::name()).into()
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, AddActorMessage<R, A>> for GcActor<R, A> {
    async fn handle(&mut self, msg: AddActorMessage<R, A>, self_ctx: &ActorContext<R>) {
        let Some(ctx) = msg.weak_ctx.upgrade() else {
            return;
        };

        let sent_counter = ctx.sent_count();
        let processed_counter = ctx.processed_count();

        self.actors.insert(
            msg.id,
            ActorStats {
                weak_ctx: msg.weak_ctx,
                sent_counter,
                processed_counter,
                last_activity_timestamp: Instant::now(),
                last_check_timestamp: Utc::now(),
            },
        );

        if self.collection_started {
            return;
        }

        self.collection_started = true;

        let self_addr = self_ctx.addr::<Self::VirtualActor>((), None);
        let self_addr = match self_addr {
            Ok(addr) => addr,
            Err(err) => {
                eprintln!("Failed to get GcActor address: {err:?}");
                return;
            }
        };

        if let Err(e) = self_addr.dispatch_local(GcActorsMessage).await {
            eprintln!("Failed to dispatch GcActorsMessage: {e:?}");
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, GcActorsMessage> for GcActor<R, A> {
    #[allow(clippy::print_stdout)]
    async fn handle(&mut self, _: GcActorsMessage, ctx: &ActorContext<R>) {
        if self.actors.is_empty() {
            self.collection_started = false;
            return;
        }
        let self_addr = ctx.addr::<Self::VirtualActor>((), None);
        let self_addr = match self_addr {
            Ok(addr) => addr,
            Err(err) => {
                eprintln!("Failed to get GcActor address: {err:?}");
                return;
            }
        };

        let gc_period = self.gc_period;
        R::schedule_local_task(move || async move {
            R::sleep(gc_period).await;
            if let Err(e) = self_addr.dispatch_local(GcActorsMessage).await {
                eprintln!("Failed to dispatch GcActorsMessage: {e:?}");
            }
        });

        let ids = self.actors.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let Some(state) = self.actors.get_mut(&id) else {
                if let Err(err) = self.actor_registry.remove::<A>(&id) {
                    eprintln!("Failed to remove actor {id:?}: {err}");
                }
                continue;
            };

            let Some(ctx) = state.weak_ctx.upgrade() else {
                // Actor is dead, remove it from the list
                self.actors.remove(&id);
                if let Err(err) = self.actor_registry.remove::<A>(&id) {
                    eprintln!("Failed to remove actor {id:?}: {err}");
                }
                continue;
            };

            if ctx.is_finished() {
                // Actor is finished, remove it from the list
                self.actors.remove(&id);
                if let Err(err) = self.actor_registry.remove::<A>(&id) {
                    eprintln!("Failed to remove actor {id:?}: {err}");
                }
                continue;
            }

            let Some(idle_timeout) = ctx.parameters().idle_timeout else {
                // No idle timeout, skip
                continue;
            };

            let current_sent = ctx.sent_count();
            let current_processed = ctx.processed_count();
            let now = Instant::now();

            state.last_check_timestamp = Utc::now();

            // if message was sent or processed
            if current_sent != state.sent_counter || current_processed != state.processed_counter {
                // update state
                state.sent_counter = current_sent;
                state.processed_counter = current_processed;
                state.last_activity_timestamp = now;
                continue;
            }

            let elapsed = now.duration_since(state.last_activity_timestamp);
            // check idle timeout
            if elapsed < idle_timeout {
                continue;
            }

            ctx.graceful_shutdown();

            let graceful_shutdown_timeout = ctx.parameters().graceful_shutdown_timeout;

            let timeout = async {
                R::sleep(graceful_shutdown_timeout).await;
                Option::<()>::None
            };

            let wait = async {
                ctx.wait_for_finish().await;
                Some(())
            };

            if (timeout.or(wait).await).is_none() {
                eprintln!(
                    "Failed to graceful shutdown actor {id:?} after {graceful_shutdown_timeout:?}"
                );
                // Graceful shutdown timed out, force shutdown
                ctx.stop();

                let shutdown_timeout = ctx.parameters().shutdown_timeout;

                let timeout = async {
                    R::sleep(shutdown_timeout).await;
                    Option::<()>::None
                };

                let wait = async {
                    ctx.wait_for_finish().await;
                    Some(())
                };

                if (timeout.or(wait).await).is_none() {
                    eprintln!("Failed to shutdown actor {id:?} after {shutdown_timeout:?}");
                }
            }

            // Actor is finished, remove it from the list
            self.actors.remove(&id);
            if let Err(err) = self.actor_registry.remove::<A>(&id) {
                eprintln!("Failed to remove actor {id:?}: {err}");
            }
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, GetStatsMessage<A>> for GcActor<R, A> {
    async fn handle(
        &mut self,
        _: GetStatsMessage<A>,
        _: &ActorContext<R>,
    ) -> <GetStatsMessage<A> as v_core::message::Message>::Result {
        let mut res = HashMap::new();

        for (k, v) in &self.actors {
            res.insert(k.clone(), v.view());
        }

        res
    }
}
