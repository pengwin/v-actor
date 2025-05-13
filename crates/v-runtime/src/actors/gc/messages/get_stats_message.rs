use std::{collections::HashMap, marker::PhantomData, sync::OnceLock};

use v_core::{
    message::{Message, MessageName},
    virtual_actor::VirtualActor,
};

use crate::actors::gc::actor_stats::ActorStatsView;

/// Gets the stats of the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct GetStatsMessage< A: VirtualActor> {
    _a: PhantomData<fn(A) -> A>,
}

impl< A: VirtualActor> Default for GetStatsMessage< A> {
    fn default() -> Self {
        Self {
            
            _a: PhantomData,
        }
    }
}

impl< A: VirtualActor> Message for GetStatsMessage< A> {
    type Result = HashMap<A::Id, ActorStatsView>;

    fn name() -> MessageName {
        static ACTOR_NAME: OnceLock<MessageName> = OnceLock::new();
        ACTOR_NAME
            .get_or_init(|| format!("{}<{}>", stringify!(GetStatsMessage), A::name()).into())
            .clone()
    }
}
