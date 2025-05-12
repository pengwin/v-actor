use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chrono::Utc;
use v_async_runtime::AsyncRuntime;
use v_core::{
    context::{ActorContext, MessageContext, RequestContext},
    registry::WeakVirtualActorRegistry,
    virtual_actor::VirtualActor,
};

use super::{
    GcVirtualActor,
    actor_stats::ActorStats,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
};

/// Garbage collector for actor.
pub struct GarbageCollectorForActor<R: AsyncRuntime, A: VirtualActor> {
    /// Flag indicating if garbage collection is started.
    pub collection_started: bool,
    actor_registry: WeakVirtualActorRegistry<R>,
    actors: HashMap<A::Id, ActorStats<R>>,
    /// Idle timeout
    /// period of time the actor will wait for a message before shutting down.
    idle_timeout: Duration,
    /// Garbage collection check period
    /// period of time garbage collection actor will check state of this actor
    /// if None it won't be scheduled.
    gc_period: Duration,
}

impl<R: AsyncRuntime, A: VirtualActor> GarbageCollectorForActor<R, A> {
    /// Creates a new garbage collector for actor.
    #[must_use]
    pub fn new(
        idle_timeout: Duration,
        gc_period: Duration,
        actor_registry: &WeakVirtualActorRegistry<R>,
    ) -> Self {
        Self {
            collection_started: false,
            actor_registry: actor_registry.clone(),
            actors: HashMap::new(),
            gc_period,
            idle_timeout,
        }
    }

    /// Adds actor to garbage collector.
    pub async fn add_actor(
        &mut self,
        msg: MessageContext<R, AddActorMessage<R, A>>,
        self_ctx: &ActorContext<R, GcVirtualActor<A>>,
    ) {
        let Some(ctx) = msg.message.weak_ctx.upgrade() else {
            // actor stopped
            return;
        };

        let sent_counter = ctx.sent_count();
        let processed_counter = ctx.processed_count();

        self.actors.insert(
            msg.message.id,
            ActorStats {
                weak_ctx: msg.message.weak_ctx,
                sent_counter,
                processed_counter,
                last_activity_timestamp: Instant::now(),
                last_check_timestamp: Utc::now(),
            },
        );

        // if garbage collection is not started, start it
        if self.collection_started {
            return;
        }

        if !msg.message.start_gc {
            return;
        }

        // get self address

        if let Err(e) = self_ctx
            .self_dispatch(MessageContext {
                message: GcActorsMessage { start_gc: true },
                request_context: RequestContext {
                    request_span: tracing::Span::current(),
                    request_cancellation_token: msg
                        .request_context
                        .request_cancellation_token
                        .clone(),
                },
            })
            .await
        {
            tracing::error!("Failed to dispatch GcActorsMessage: {e:?}");
        }

        self.collection_started = true;
    }

    /// Garbage collect actors.
    pub fn gc_actors(
        &mut self,
        msg: &MessageContext<R, GcActorsMessage>,
        self_ctx: &ActorContext<R, GcVirtualActor<A>>,
    ) {
        // all actors collected, stop collection
        if self.actors.is_empty() {
            self.collection_started = false;
            return;
        }

        if msg.message.start_gc {
            let msg = MessageContext {
                message: GcActorsMessage { start_gc: true },
                request_context: RequestContext {
                    request_span: tracing::Span::current(),
                    request_cancellation_token: msg
                        .request_context
                        .request_cancellation_token
                        .clone(),
                },
            };
            self_ctx.schedule_dispatch(msg, self.gc_period);
        }

        let ids = self.actors.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let Some(state) = self.actors.get_mut(&id) else {
                // already removed
                continue;
            };

            let Some(ctx) = state.weak_ctx.upgrade() else {
                // Actor is dead, remove it from the list
                self.actors.remove(&id);
                self.remove_actor(&id);
                continue;
            };

            if ctx.is_finished() {
                // Actor is finished, remove it from the list
                self.actors.remove(&id);
                self.remove_actor(&id);
                continue;
            }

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
            if elapsed < self.idle_timeout {
                continue;
            }

            tracing::info!(
                "Actor[{}] with id `{:?}` is idle for {:?}, gracefully shutting down",
                A::name(),
                id,
                elapsed
            );
            ctx.graceful_shutdown();
        }
    }

    /// Collects stats for all actors.
    #[must_use]
    pub fn collect_stats(&self) -> <GetStatsMessage<R, A> as v_core::message::Message>::Result {
        let mut res = HashMap::new();

        for (k, v) in &self.actors {
            res.insert(k.clone(), v.view());
        }

        res
    }

    fn remove_actor(&self, id: &A::Id) {
        let Some(actor_registry) = self.actor_registry.upgrade() else {
            tracing::error!("Actor registry dropped");
            return;
        };

        if let Err(err) = actor_registry.remove_if_stopped::<A>(id) {
            tracing::error!("Failed to remove actor {id:?}: {err}");
        }
    }
}
