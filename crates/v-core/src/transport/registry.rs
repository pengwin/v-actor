use std::marker::PhantomData;

use v_async_runtime::AsyncRuntime;

use crate::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

/// Trait for transport registry
pub trait TransportRegistry<R: AsyncRuntime> {
    /// Register a message in the transport
    #[must_use]
    fn register<A, M>(self) -> Self
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<R>: FromMessage<R, M>;
}

/// Fake registry. Used to count registered messages by envelope.
pub struct MarkerTransportRegistry<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    pub registrations_count: usize,
}

impl<R: AsyncRuntime> Default for MarkerTransportRegistry<R> {
    fn default() -> Self {
        Self {
            _r: PhantomData,
            registrations_count: 0,
        }
    }
}

impl<R: AsyncRuntime> TransportRegistry<R> for MarkerTransportRegistry<R> {
    fn register<A, M>(self) -> Self
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<R>: FromMessage<R, M>,
    {
        Self {
            _r: PhantomData,
            registrations_count: self.registrations_count + 1,
        }
    }
}
