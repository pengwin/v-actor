use v_async_runtime::AsyncRuntime;

use crate::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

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
