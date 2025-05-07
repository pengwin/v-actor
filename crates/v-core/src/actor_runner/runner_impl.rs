use std::panic::AssertUnwindSafe;

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorId, ActorRunnerParameters, ActorVirtualRef,
        LocalWeakActorContext,
    },
    actor_runner::runner_trait::VirtualActorRunner,
    context::{ActorContext, Context},
    mailbox::new_mailbox,
    message::Envelope,
    message::HandleBy,
    utils::{BoxedFuture, Promise, PromiseResolver},
};

use super::error::ActorRunnerError;

type OptionResolver<R, LA> = Option<PromiseResolver<R, LocalWeakActorContext<R, LA>>>;

pub struct ActorRunner<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    id: ActorId<R, F::Actor>,
    parameters: ActorRunnerParameters<R, F>,
    ctx_promise_resolver: OptionResolver<R, F::Actor>,
    ctx: Option<Context<R>>,
}

impl<R, F> ActorRunner<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    pub fn new(
        id: &ActorId<R, F::Actor>,
        parameters: ActorRunnerParameters<R, F>,
        ctx: Context<R>,
    ) -> (Promise<R, LocalWeakActorContext<R, F::Actor>>, Self) {
        let (ctx_promise_resolver, mbox_promise) =
            Promise::<R, LocalWeakActorContext<R, F::Actor>>::new();
        let ctx_promise_resolver = Some(ctx_promise_resolver);
        (
            mbox_promise,
            Self {
                id: id.clone(),
                parameters,
                ctx_promise_resolver,
                ctx: Some(ctx),
            },
        )
    }

    async fn run_inner_with_catch(&mut self) -> Result<(), ActorRunnerError> {
        let Some(ctx) = self.ctx.take() else {
            return Err(ActorRunnerError::AlreadyStarted(format!(
                "Actor[{}] with id {:?} already started",
                F::Actor::name(),
                &self.id
            )));
        };

        let weak_ctx = ctx.downgrade();
        tracing::info!(
            "Starting Actor[{}] with id `{:?}`",
            F::Actor::name(),
            &self.id
        );

        let fut = AssertUnwindSafe(self.run_inner(ctx));
        let res = fut.catch_unwind().await;
        let res = match res {
            Ok(res) => res,
            Err(panic) => {
                tracing::error!(
                    "Actor[{}] with id `{:?}` panicked: {:?}",
                    F::Actor::name(),
                    &self.id,
                    &panic
                );
                return Err(ActorRunnerError::from_panic(&panic));
            }
        };

        if let Some(ctx) = weak_ctx.upgrade() {
            ctx.notify_finish();
        }

        if let Err(err) = res {
            tracing::error!(
                "Actor[{}] with id `{:?}` finished with error: {:?}",
                F::Actor::name(),
                &self.id,
                &err
            );
            return Err(err);
        }

        tracing::info!(
            "Actor[{}] with id `{:?}` finished ",
            F::Actor::name(),
            &self.id,
        );

        Ok(())
    }

    async fn run_inner(&mut self, ctx: Context<R>) -> Result<(), ActorRunnerError> {
        let Some(ctx_resolver) = self.ctx_promise_resolver.take() else {
            return Err(ActorRunnerError::AlreadyStarted(format!(
                "Actor[{}] with id {:?} already started",
                F::Actor::name(),
                &self.id
            )));
        };

        let mut local_actor = self
            .parameters
            .factory
            .create(self.id.clone(), &ctx)
            .await?;

        let (mbox_tx, mut mbox_rx) =
            new_mailbox::<R, ActorVirtualRef<R, F::Actor>>(self.parameters.mailbox_size());

        let actor_ctx = ActorContext::new(&self.id, ctx, &mbox_tx);
        let weak_ctx = actor_ctx.downgrade();

        ctx_resolver
            .resolve(weak_ctx)
            .map_err(ActorRunnerError::MailboxPromiseResolve)?;

        tracing::debug!(
            "Actor[{}] with id `{:?}` starting processing messages",
            F::Actor::name(),
            &self.id
        );

        while let Some(envelope) = mbox_rx.recv(&actor_ctx).await {
            let message_name = envelope.message_name();
            tracing::trace!(
                "Actor[{}] with id `{:?}` start processing message {}",
                F::Actor::name(),
                &self.id,
                message_name,
            );
            let handle_res = envelope.handle_by(&mut local_actor, &actor_ctx).await;
            if let Err(err) = handle_res {
                tracing::error!(
                    "Actor[{}] with id `{:?}` error processing message {}: {:?}",
                    F::Actor::name(),
                    &self.id,
                    message_name,
                    &err
                );
                return Err(ActorRunnerError::MessageProcessingError(err));
            }
            actor_ctx.ctx().increment_processed_count();
        }

        Ok(())
    }
}

impl<R, F> VirtualActorRunner<R> for ActorRunner<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    fn run<'async_trait>(
        &'async_trait mut self,
    ) -> BoxedFuture<'async_trait, Result<(), ActorRunnerError>>
    where
        Self: 'async_trait,
    {
        Box::pin(self.run_inner_with_catch())
    }
}
