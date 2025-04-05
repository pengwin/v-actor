use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;

use crate::{
    message::{Envelope, FromMessage, HandleBy, Message, MessageHandler},
    context::ActorContext,
    utils::{PromiseError, PromiseResolver},
};

use super::{ActorSpawner, messages::SpawnActorMessage};

pub struct ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    message: SpawnActorMessage<R>,
    result_promise: Option<PromiseResolver<R, <SpawnActorMessage<R> as Message>::Result>>,
}

impl<R> Envelope<R> for ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    fn message_name(&self) -> crate::message::MessageName {
        stringify!(ActorSpawnerEnvelope)
    }

    fn supported_messages() -> HashSet<crate::message::MessageName> {
        let mut messages = HashSet::new();
        messages.insert(stringify!(ActorSpawnerEnvelope));
        messages
    }
}

impl<R: AsyncRuntime> FromMessage<R, SpawnActorMessage<R>> for ActorSpawnerEnvelope<R> {
    fn from_message(
        message: SpawnActorMessage<R>,
        result_promise: Option<PromiseResolver<R, <SpawnActorMessage<R> as Message>::Result>>,
    ) -> Self {
        Self {
            message,
            result_promise,
        }
    }
}

impl<R> HandleBy<R, ActorSpawner<R>> for ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    async fn handle_by(
        self,
        actor: &mut ActorSpawner<R>,
        ctx: &ActorContext<R>,
    ) -> Result<(), PromiseError> {
        let result = actor.handle(self.message, ctx).await;
        if let Some(promise) = self.result_promise {
            promise.resolve(result)?;
        }
        Ok(())
    }
}
