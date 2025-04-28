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
    message::HandleBy,
    utils::{BoxedFuture, Promise, PromiseResolver},
};

use super::error::ActorRunnerError;

type OptionResolver<R, LA> = Option<PromiseResolver<R, LocalWeakActorContext<R, LA>>>;

pub struct ActorRunner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    id: ActorId<R, LA>,
    parameters: ActorRunnerParameters<R, LA>,
    ctx_promise_resolver: OptionResolver<R, LA>,
    ctx: Option<Context<R>>,
}

impl<R, LA> ActorRunner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(
        id: &ActorId<R, LA>,
        parameters: ActorRunnerParameters<R, LA>,
        ctx: Context<R>,
    ) -> (Promise<R, LocalWeakActorContext<R, LA>>, Self) {
        let (ctx_promise_resolver, mbox_promise) =
            Promise::<R, LocalWeakActorContext<R, LA>>::new();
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
                LA::name(),
                &self.id
            )));
        };

        let weak_ctx = ctx.downgrade();
        let fut = AssertUnwindSafe(self.run_inner(ctx));
        let res = fut.catch_unwind().await?;

        if let Some(ctx) = weak_ctx.upgrade() {
            ctx.notify_finish();
        }

        res
    }

    async fn run_inner(&mut self, ctx: Context<R>) -> Result<(), ActorRunnerError> {
        let Some(ctx_resolver) = self.ctx_promise_resolver.take() else {
            return Err(ActorRunnerError::AlreadyStarted(format!(
                "Actor[{}] with id {:?} already started",
                LA::name(),
                &self.id
            )));
        };

        let mut local_actor = self
            .parameters
            .factory
            .create(self.id.clone(), &ctx)
            .await?;

        let (mbox_tx, mut mbox_rx) =
            new_mailbox::<R, ActorVirtualRef<R, LA>>(self.parameters.mailbox_size());

        let actor_ctx = ActorContext::new(&self.id, ctx, &mbox_tx);
        let weak_ctx = actor_ctx.downgrade();

        ctx_resolver
            .resolve(weak_ctx)
            .map_err(ActorRunnerError::MailboxPromiseResolve)?;

        while let Some(envelope) = mbox_rx.recv(&actor_ctx).await {
            let handle_res = envelope.handle_by(&mut local_actor, &actor_ctx).await;
            if let Err(err) = handle_res {
                return Err(ActorRunnerError::MessageProcessingError(err));
            }
            actor_ctx.ctx().increment_processed_count();
        }

        Ok(())
    }
}

impl<R, LA> VirtualActorRunner<R> for ActorRunner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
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
