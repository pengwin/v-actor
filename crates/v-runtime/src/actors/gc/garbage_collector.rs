use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chrono::Utc;
use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;
use v_core::{
    context::ActorContext,
    message::{MessageProcessingError, Responder},
    registry::VirtualActorRegistry,
    virtual_actor::VirtualActor,
};

use super::{
    GcAddrProvider,
    actor_stats::ActorStats,
    messages::{
        AddActorMessage, AddAnyActorMessage, GcActorsMessage, GetAnyStatsMessage, GetStatsMessage,
    },
};

type BoxedFuture<'a> = v_core::utils::BoxedFuture<'a, Result<(), MessageProcessingError>>;

pub trait GarbageCollector<R: AsyncRuntime>: Send {
    /// Add actor to garbage collector.
    fn add_actor<'async_trait>(
        &'async_trait mut self,
        gc_actor_id: &'async_trait str,
        boxed_msg: Box<dyn AddAnyActorMessage<R>>,
        ctx: &'async_trait ActorContext<R>,
    ) -> BoxedFuture<'async_trait>
    where
        Self: 'async_trait;

    /// Garbage collect actors.
    fn gc_actors<'async_trait>(
        &'async_trait mut self,
        msg: GcActorsMessage,
        responder: Option<Responder<R, GcActorsMessage>>,
        ctx: &'async_trait ActorContext<R>,
    ) -> BoxedFuture<'async_trait>
    where
        Self: 'async_trait;

    /// Collect stats of actors.
    fn collect_stats(
        &self,
        boxed_msg: Box<dyn GetAnyStatsMessage<R>>,
    ) -> Result<(), MessageProcessingError>;
}

/// Garbage collector for actor.
pub struct GarbageCollectorForActor<R: AsyncRuntime, A: VirtualActor> {
    collection_started: bool,
    actor_registry: VirtualActorRegistry<R>,
    actors: HashMap<A::Id, ActorStats<R>>,
    gc_period: Option<Duration>,
    idle_timeout: Option<Duration>,
}

impl<R: AsyncRuntime, A: VirtualActor> GarbageCollector<R> for GarbageCollectorForActor<R, A> {
    fn add_actor<'async_trait>(
        &'async_trait mut self,
        gc_actor_id: &'async_trait str,
        boxed_msg: Box<dyn AddAnyActorMessage<R>>,
        ctx: &'async_trait ActorContext<R>,
    ) -> BoxedFuture<'async_trait>
    where
        Self: 'async_trait,
    {
        Box::pin(async move {
            let Some((msg, responder)) = AddActorMessage::<R, A>::unbox_any(boxed_msg) else {
                eprintln!("Failed to unbox AddActorMessage");
                return Err(MessageProcessingError::InvalidMessage(
                    "Failed to unbox AddActorMessage".to_string(),
                ));
            };

            if gc_actor_id != A::name() {
                let mgs = format!("Invalid actor id: {gc_actor_id}, expected: {}", A::name());
                return Err(MessageProcessingError::InvalidMessage(mgs));
            }

            self.add_actor_inner(msg, ctx).await;

            if let Some(responder) = responder {
                responder.respond(Ok(()))?;
            }

            Ok(())
        })
    }

    fn gc_actors<'async_trait>(
        &'async_trait mut self,
        msg: GcActorsMessage,
        responder: Option<Responder<R, GcActorsMessage>>,
        ctx: &'async_trait ActorContext<R>,
    ) -> BoxedFuture<'async_trait>
    where
        Self: 'async_trait,
    {
        Box::pin(async move {
            self.gc_actors(msg, ctx).await;

            if let Some(responder) = responder {
                responder.respond(Ok(()))?;
            }
            Ok(())
        })
    }

    fn collect_stats(
        &self,
        boxed_msg: Box<dyn GetAnyStatsMessage<R>>,
    ) -> Result<(), MessageProcessingError> {
        let Some((_, responder)) = GetStatsMessage::<R, A>::unbox_any(boxed_msg) else {
            eprintln!("Failed to unbox GetStatsMessage");
            return Ok(());
        };
        let stats = self.collect_stats();
        if let Some(responder) = responder {
            responder.respond(Ok(stats))?;
        }
        Ok(())
    }
}

impl<R: AsyncRuntime, A: VirtualActor> GarbageCollectorForActor<R, A> {
    pub fn new(actor_registry: &VirtualActorRegistry<R>) -> Self {
        Self {
            collection_started: false,
            actor_registry: actor_registry.clone(),
            actors: HashMap::new(),
            gc_period: None,
            idle_timeout: None,
        }
    }

    async fn add_actor_inner(&mut self, msg: AddActorMessage<R, A>, self_ctx: &ActorContext<R>) {
        let Some(ctx) = msg.weak_ctx.upgrade() else {
            return;
        };

        let Some(gc_period) = ctx.parameters().gc_period else {
            // No gc period, skip
            return;
        };

        let Some(idle_timeout) = ctx.parameters().idle_timeout else {
            // No idle timeout, skip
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

        self.gc_period = Some(gc_period);
        self.idle_timeout = Some(idle_timeout);

        if self.collection_started {
            return;
        }

        self.collection_started = true;

        let self_addr = self_ctx.gc_addr::<A>();
        let self_addr = match self_addr {
            Ok(addr) => addr,
            Err(err) => {
                eprintln!("Failed to get GcActor address: {err:?}");
                return;
            }
        };

        if let Err(e) = self_addr.gc_actors().await {
            eprintln!("Failed to dispatch GcActorsMessage: {e:?}");
        }
    }

    async fn gc_actors(&mut self, _: GcActorsMessage, self_ctx: &ActorContext<R>) {
        let Some(gc_period) = self.gc_period else {
            // No gc period, skip
            return;
        };

        if self.actors.is_empty() {
            self.collection_started = false;
            return;
        }
        let self_addr = self_ctx.gc_addr::<A>();
        let self_addr = match self_addr {
            Ok(addr) => addr,
            Err(err) => {
                eprintln!("Failed to get GcActor address: {err:?}");
                return;
            }
        };

        R::schedule_local_task(move || async move {
            R::sleep(gc_period).await;
            if let Err(e) = self_addr.gc_actors().await {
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

    fn collect_stats(&self) -> <GetStatsMessage<R, A> as v_core::message::Message>::Result {
        let mut res = HashMap::new();

        for (k, v) in &self.actors {
            res.insert(k.clone(), v.view());
        }

        res
    }
}
