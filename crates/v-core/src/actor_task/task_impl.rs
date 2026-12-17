use std::panic::AssertUnwindSafe;

use futures_lite::FutureExt;

use crate::{
    actor::{Actor, ActorEnvelope, ActorFactory, ActorId, ActorRunnerParameters, ActorVirtualRef},
    actor_task::task_trait::VirtualActorTask,
    context::ActorContext,
    message::{HandleBy, MessageEnvelope},
    utils::BoxedFuture,
    virtual_actor::VirtualActor,
};

use super::error::ActorRunnerError;

type FactoryA<F> = ActorVirtualRef<<F as ActorFactory>::Actor>;
type FactoryCtx<F> = ActorContext<FactoryA<F>>;

struct ActorErrorWithCtx<F>
where
    F: ActorFactory,
{
    error: ActorRunnerError,
    ctx: FactoryCtx<F>,
}

impl<F> From<(ActorRunnerError, FactoryCtx<F>)> for ActorErrorWithCtx<F>
where
    F: ActorFactory,
{
    fn from(value: (ActorRunnerError, FactoryCtx<F>)) -> Self {
        Self {
            error: value.0,
            ctx: value.1,
        }
    }
}

/// Implementation of `VirtualActorTask` which is used to run virtual actor on the executor.
pub struct ActorTask<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    id: ActorId<F::Actor>,
    parameters: ActorRunnerParameters<F>,
    ctx: Option<FactoryCtx<F>>,
    span: tracing::Span,
}

impl<F> ActorTask<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    pub(crate) fn new(
        id: &ActorId<F::Actor>,
        parameters: ActorRunnerParameters<F>,
        ctx: FactoryCtx<F>,
    ) -> Self {
        let span = tracing::info_span!(
            parent: ctx.runtime_ref().span(),
            "actor",
            actor = %F::Actor::name(),
            virtual_actor = %<<F::Actor as Actor>::VirtualActor as VirtualActor>::name(),
            id = ?id,
        );
        Self {
            id: id.clone(),
            parameters,
            ctx: Some(ctx),
            span,
        }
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
                self.id
            )));
        };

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

        match res {
            Ok(actor_ctx) => {
                // actor context should be dropped here
                drop(actor_ctx);
                tracing::info!("Actor finished");
                Ok(())
            }
            Err(err) => {
                let actor_ctx = err.ctx;
                // actor context should be dropped here
                drop(actor_ctx);
                let err = err.error;
                tracing::error!("Actor finished with error: {err:?}",);
                return Err(err);
            }
        }
    }

    async fn run_inner(
        &self,
        actor_ctx: FactoryCtx<F>,
    ) -> Result<FactoryCtx<F>, ActorErrorWithCtx<F>> {
        let factory_result = self
            .parameters
            .factory
            .create(self.id.clone(), actor_ctx.runtime_ref())
            .await;

        let mut local_actor = match factory_result {
            Ok(actor) => actor,
            Err(err) => {
                let err = ActorRunnerError::from(err);
                return Err((err, actor_ctx).into());
            }
        };

        tracing::debug!("Actor starting processing messages");

        let actor_ctx = Self::process_envelopes(&mut local_actor, actor_ctx).await?;

        local_actor.on_shutdown().await;

        Ok(actor_ctx)
    }

    async fn process_envelopes(
        actor: &mut F::Actor,
        actor_ctx: FactoryCtx<F>,
    ) -> Result<FactoryCtx<F>, ActorErrorWithCtx<F>> {
        let Some(mut mbox_rx) = actor_ctx.take_mailbox_rx() else {
            let err = ActorRunnerError::AlreadyStarted(format!(
                "Actor[{}] with id {:?} mailbox already taken",
                F::Actor::name(),
                actor_ctx.id(),
            ));
            return Err((err, actor_ctx).into());
        };

        // Notify that the actor has started
        actor_ctx.notify_started();
        tracing::info!("Actor started",);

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
                let err = ActorRunnerError::MessageProcessingError(err);
                return Err((err, actor_ctx).into());
            }
            actor_ctx.increment_processed_count();
        }
        Ok(actor_ctx)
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
