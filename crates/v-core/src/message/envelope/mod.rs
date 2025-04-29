mod from_message_trait;
mod handle_by_trait;

use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;

use crate::virtual_actor::VirtualActor;

use super::{Message, MessageName, Responder};

pub use from_message_trait::FromMessage;
pub use handle_by_trait::HandleBy;

/// Trait for transport registry
pub trait TransportRegistry<R: AsyncRuntime, A: VirtualActor> {
    /// Register a message in the transport
    #[must_use]
    fn register<M>(self) -> Self
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<R>: FromMessage<R, M>;
}

/// Envelope for messages for an actor.
pub trait Envelope<R: AsyncRuntime>: Send {
    /// The name of the message
    fn message_name(&self) -> MessageName;

    /// The set of supported messages which can be wrapped in this envelope.
    fn supported_messages() -> HashSet<MessageName>;

    /// Register remote available messages in the transport
    fn register_remotes<T: TransportRegistry<R, A>, A: VirtualActor<Envelope<R> = Self>>(t: T)
    -> T;
}

/// Default envelope implementation as placeholder for envelope.
pub type DefaultEnvelope<R> = ((), Option<Responder<R, ()>>);

impl<R: AsyncRuntime> Envelope<R> for DefaultEnvelope<R> {
    fn message_name(&self) -> MessageName {
        <() as Message>::name()
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(<() as Message>::name());
        res
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry<R, A>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t.register::<()>()
    }
}
