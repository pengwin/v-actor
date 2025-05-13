use std::marker::PhantomData;

use v_async_runtime::AsyncRuntime;

use crate::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

/// Trait for transport registry
pub trait TransportRegistry {
    /// Register a message in the transport
    #[must_use]
    fn register<A, M>(self) -> Self
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage< M>;
}

/// Fake registry. Used to count registered messages by envelope.
#[derive(Default)]
pub struct MarkerTransportRegistry {
    pub registrations_count: usize,
}

impl TransportRegistry for MarkerTransportRegistry {
    fn register<A, M>(self) -> Self
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage< M>,
    {
        Self {
            
            registrations_count: self.registrations_count + 1,
        }
    }
}
