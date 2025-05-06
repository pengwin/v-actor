//! This module contains utility functions for generating URLs for sending and dispatching messages

use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

/// Url for the send message endpoint
#[must_use]
pub fn actor_send_uri<R, A, M>() -> String
where
    R: AsyncRuntime,
    A: VirtualActor,
    A::Envelope<R>: FromMessage<R, M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    <A as VirtualActor>::Envelope<R>: FromMessage<R, M>,
{
    format!("/actor/{}/send/{}", A::name(), M::name())
}

/// Url for the dispatch message endpoint
#[must_use]
pub fn actor_dispatch_uri<R, A, M>() -> String
where
    R: AsyncRuntime,
    A: VirtualActor,
    A::Envelope<R>: FromMessage<R, M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    <A as VirtualActor>::Envelope<R>: FromMessage<R, M>,
{
    format!("/actor/{}/dispatch/{}", A::name(), M::name())
}
