use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chrono::Utc;

use v_core::{
    context::{ActorContext, MessageContext, RequestContext},
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

use super::{
    GcVirtualActor,
    actor_stats::ActorStats,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
};

use v_verified_runtime::gc::{
    ActorObservation, GcAction, GcPassSchedule, TrackedActor, evaluate_gc_actor, evaluate_gc_pass,
};

/// Garbage collector for actor.
pub struct GarbageCollectorForActor<A: VirtualActor> {
    /// Flag indicating if garbage collection is started.
    pub collection_started: bool,
    actors: HashMap<A::Id, ActorStats<A>>,
    /// Monotonic origin used to convert `Instant` into `u64` ticks.
    epoch: Instant,
    /// Idle timeout
    /// period of time the actor will wait for a message before shutting down.
    idle_timeout: Duration,
    /// Garbage collection check period
    /// period of time garbage collection actor will check state of this actor
    /// if None it won't be scheduled.
    gc_period: Duration,
}

impl<A: VirtualActor> GarbageCollectorForActor<A> {
    /// Creates a new garbage collector for actor.
    #[must_use]
    pub fn new(idle_timeout: Duration, gc_period: Duration) -> Self {
        Self {
            collection_started: false,
            actors: HashMap::new(),
            epoch: Instant::now(),
            gc_period,
            idle_timeout,
        }
    }

    /// Adds actor to garbage collector.
    pub async fn add_actor(
        &mut self,
        msg: MessageContext<AddActorMessage<A>>,
        self_ctx: &ActorContext<GcVirtualActor<A>>,
    ) {
        if msg.message.actor_ref.is_terminal() {
            // actor stopped
            return;
        }

        let Some(stats) = msg.message.actor_ref.stats() else {
            // actor stopped
            return;
        };

        let sent_counter = stats.sent_messages;
        let processed_counter = stats.processed_messages;

        self.actors.insert(
            msg.message.id,
            ActorStats {
                actor_ref: msg.message.actor_ref.clone(),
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
        msg: &MessageContext<GcActorsMessage>,
        self_ctx: &ActorContext<GcVirtualActor<A>>,
    ) {
        match evaluate_gc_pass(self.actors.len(), msg.message.start_gc) {
            GcPassSchedule::StopCollection => {
                self.collection_started = false;
                return;
            }
            GcPassSchedule::ScheduleNextTick => {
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
            GcPassSchedule::RunOnce => {}
        }

        let idle_timeout_us = u64::try_from(self.idle_timeout.as_micros()).unwrap_or(u64::MAX);
        let ids = self.actors.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let Some(state) = self.actors.get_mut(&id) else {
                continue;
            };

            let is_terminal = state.actor_ref.is_terminal();
            let current_stats = if is_terminal {
                None
            } else {
                state.actor_ref.stats()
            };

            let now = Instant::now();
            let now_us = u64::try_from(now.saturating_duration_since(self.epoch).as_micros())
                .unwrap_or(u64::MAX);
            let last_activity_us = u64::try_from(
                state
                    .last_activity_timestamp
                    .saturating_duration_since(self.epoch)
                    .as_micros(),
            )
            .unwrap_or(u64::MAX);

            let tracker = TrackedActor {
                sent_counter: state.sent_counter,
                processed_counter: state.processed_counter,
                last_activity_ms: last_activity_us,
            };
            let obs = match current_stats {
                Some(stats) => ActorObservation {
                    is_terminal,
                    has_stats: true,
                    sent_messages: stats.sent_messages,
                    processed_messages: stats.processed_messages,
                },
                None => ActorObservation {
                    is_terminal,
                    has_stats: false,
                    sent_messages: 0,
                    processed_messages: 0,
                },
            };

            let step = evaluate_gc_actor(tracker, obs, now_us, idle_timeout_us);
            match step.action {
                GcAction::Remove => {
                    self.actors.remove(&id);
                    Self::remove_actor(self_ctx.runtime_ref(), &id);
                }
                GcAction::KeepActive => {
                    state.last_check_timestamp = Utc::now();
                    if step.tracker.last_activity_ms != last_activity_us {
                        state.sent_counter = step.tracker.sent_counter;
                        state.processed_counter = step.tracker.processed_counter;
                        state.last_activity_timestamp = now;
                    }
                }
                GcAction::GracefulShutdown => {
                    state.last_check_timestamp = Utc::now();
                    let elapsed = now.duration_since(state.last_activity_timestamp);
                    tracing::info!(
                        "Actor[{}] with id `{:?}` is idle for {:?}, gracefully shutting down",
                        A::name(),
                        id,
                        elapsed
                    );
                    state.actor_ref.graceful_shutdown();
                }
            }
        }
    }

    /// Collects stats for all actors.
    #[must_use]
    pub fn collect_stats(&self) -> <GetStatsMessage<A> as v_core::message::Message>::Result {
        let mut res = HashMap::new();

        for (k, v) in &self.actors {
            res.insert(k.clone(), v.view());
        }

        res
    }

    fn remove_actor(runtime_ref: &RuntimeRef, id: &A::Id) {
        if let Err(err) = runtime_ref.remove_if_stopped::<A>(id) {
            tracing::error!("Failed to remove actor {id:?}: {err}");
        }
    }
}
