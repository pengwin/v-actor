use std::panic::AssertUnwindSafe;

use futures_lite::FutureExt;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorId, ActorRunnerParameters, ActorVirtualRef,
        LocalWeakActorContext,
    },
    actor_task::task_trait::VirtualActorTask,
    context::ActorContext,
    message::{HandleBy, MessageEnvelope},
    utils::{BoxedFuture, Promise, PromiseResolver},
    virtual_actor::VirtualActor,
};

use super::error::ActorRunnerError;

type OptionResolver<LA> = Option<PromiseResolver<LocalWeakActorContext<LA>>>;

type FactoryA<F> = ActorVirtualRef<<F as ActorFactory>::Actor>;
type FactoryCtx<F> = ActorContext<FactoryA<F>>;

/// Implementation of `VirtualActorTask` which is used to run virtual actor on the executor.
pub struct ActorTask<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    id: ActorId<F::Actor>,
    parameters: ActorRunnerParameters<F>,
    ctx_promise_resolver: OptionResolver<F::Actor>,
    ctx: Option<FactoryCtx<F>>,
    span: tracing::Span,
}

impl<F> ActorTask<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    pub fn new(
        id: &ActorId<F::Actor>,
        parameters: ActorRunnerParameters<F>,
        ctx: FactoryCtx<F>,
    ) -> (Promise<LocalWeakActorContext<F::Actor>>, Self) {
        let span = tracing::info_span!(
            parent: ctx.runtime_ref().span(),
            "actor",
            actor = %F::Actor::name(),
            virtual_actor = %<<F::Actor as Actor>::VirtualActor as VirtualActor>::name(),
            id = ?id,
        );
        let (ctx_promise_resolver, mbox_promise) =
            Promise::<LocalWeakActorContext<F::Actor>>::new();
        let ctx_promise_resolver = Some(ctx_promise_resolver);
        (
            mbox_promise,
            Self {
                id: id.clone(),
                parameters,
                ctx_promise_resolver,
                ctx: Some(ctx),
                span,
            },
        )
    }

    #[tracing::instrument(
        parent = &self.span,
        name = "run",
        skip(self),
        fields(
            actor = %F::Actor::name(),
            id = ?self.id,
        )
    )]
    async fn run_inner_with_catch(&mut self) -> Result<(), ActorRunnerError> {
        let Some(ctx) = self.ctx.take() else {
            return Err(ActorRunnerError::AlreadyStarted(format!(
                "Actor[{}] with id {:?} already started",
                F::Actor::name(),
                &self.id
            )));
        };

        let weak_ctx = ctx.downgrade();
        tracing::info!("Starting actor",);

        let fut = AssertUnwindSafe(self.run_inner(ctx));
        let res = fut.catch_unwind().await;
        let res = match res {
            Ok(res) => res,
            Err(panic) => {
                tracing::error!("Actor panicked: {:?}", &panic);
                return Err(ActorRunnerError::from_panic(&panic));
            }
        };

        if let Some(ctx) = weak_ctx.upgrade() {
            ctx.notify_finish();
        }

        if let Err(err) = res {
            tracing::error!("Actor finished with error: {err:?}",);
            return Err(err);
        }

        tracing::info!("Actor finished");

        Ok(())
    }

    async fn run_inner(&mut self, actor_ctx: FactoryCtx<F>) -> Result<(), ActorRunnerError> {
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
            .create(self.id.clone(), actor_ctx.runtime_ref())
            .await?;

        let weak_ctx = actor_ctx.downgrade();

        ctx_resolver
            .resolve(weak_ctx)
            .map_err(ActorRunnerError::MailboxPromiseResolve)?;

        tracing::debug!("Actor starting processing messages");

        Self::process_envelopes(&mut local_actor, actor_ctx).await?;

        local_actor.on_shutdown().await;

        Ok(())
    }

    async fn process_envelopes(
        actor: &mut F::Actor,
        actor_ctx: FactoryCtx<F>,
    ) -> Result<(), ActorRunnerError> {
        let Some(mut mbox_rx) = actor_ctx.take_mailbox_rx() else {
            return Err(ActorRunnerError::AlreadyStarted(format!(
                "Actor[{}] with id {:?} mailbox already taken",
                F::Actor::name(),
                actor_ctx.id(),
            )));
        };
        while let Some(envelope) = mbox_rx.recv(&actor_ctx).await {
            let message_name = envelope.message_name();
            tracing::trace!("Actor start processing message {}", message_name,);
            let handle_res = envelope.handle_by(actor, &actor_ctx).await;
            if let Err(err) = handle_res {
                tracing::error!(
                    "Actor error processing message {}: {:?}",
                    message_name,
                    &err
                );
                return Err(ActorRunnerError::MessageProcessingError(err));
            }
            actor_ctx.increment_processed_count();
        }
        Ok(())
    }
}

impl<F> VirtualActorTask for ActorTask<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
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
