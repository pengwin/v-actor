use std::{collections::HashMap, marker::PhantomData, sync::OnceLock};

use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{Message, MessageName},
    virtual_actor::VirtualActor,
};

use crate::actors::gc::actor_stats::ActorStatsView;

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
        static ACTOR_NAME: OnceLock<MessageName> = OnceLock::new();
        ACTOR_NAME
            .get_or_init(|| format!("{}<{}>", stringify!(GetStatsMessage), A::name()).into())
            .clone()
    }
}
