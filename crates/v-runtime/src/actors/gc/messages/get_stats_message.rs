use std::{any::Any, collections::HashMap, marker::PhantomData};

use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{Message, MessageName, MessageProcessingError, Responder},
    virtual_actor::VirtualActor,
};

use crate::actors::gc::actor_stats::ActorStatsView;

type MessageTuple<R, A> = (
    GetStatsMessage<R, A>,
    Option<Responder<R, GetStatsMessage<R, A>>>,
);

pub trait GetAnyStatsMessage<R: AsyncRuntime>: Any + Send {
    fn send_empty_response(&mut self) -> Result<(), MessageProcessingError>;
}

/// Gets the stats of the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct GetStatsMessage<R: AsyncRuntime, A: VirtualActor> {
    _r: PhantomData<fn(R) -> R>,
    _a: PhantomData<fn(A) -> A>,
}

impl<R: AsyncRuntime, A: VirtualActor> Default for GetStatsMessage<R, A> {
    fn default() -> Self {
        Self {
            _r: PhantomData,
            _a: PhantomData,
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> Message for GetStatsMessage<R, A> {
    type Result = HashMap<A::Id, ActorStatsView>;

    fn name() -> MessageName {
        stringify!(GetStatsMessage)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> GetStatsMessage<R, A> {
    pub(crate) fn box_any(
        self,
        responder: Option<Responder<R, Self>>,
    ) -> Box<dyn GetAnyStatsMessage<R>> {
        Box::new((self, responder))
    }

    pub(crate) fn unbox_any(boxed: Box<dyn GetAnyStatsMessage<R>>) -> Option<MessageTuple<R, A>> {
        let box_any: Box<dyn Any + Send> = boxed;
        let unboxed = box_any.downcast::<MessageTuple<R, A>>().ok()?;
        Some(*unboxed)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> GetAnyStatsMessage<R> for MessageTuple<R, A> {
    fn send_empty_response(&mut self) -> Result<(), MessageProcessingError> {
        let (_, responder) = self;
        if let Some(responder) = responder.take() {
            responder.respond(Ok(HashMap::new()))?;
        }
        Ok(())
    }
}
