use crate::{
    message::{FromMessage, Message},
    prelude::MessageEnvelope,
    virtual_actor::VirtualActor,
};

/// Trait for transport registry adaptor
pub trait TransportRegistryForActor<A: VirtualActor> {
    /// Register actors and their messages in the transport
    fn register_actor(&mut self);
}

/// Trait for transport registry
pub trait TransportRegistry: 'static + Sized {
    /// Register actors and their messages in the transport
    fn register_actor<A>(&mut self)
    where
        A: VirtualActor,
    {
        <A::Envelope as MessageEnvelope>::register_remotes::<Self, A>(self);
    }

    /// Register a message in the transport
    fn register_message<A, M>(&mut self)
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>;
}

impl<A: VirtualActor, T: TransportRegistry> TransportRegistryForActor<A> for T {
    fn register_actor(&mut self) {
        self.register_actor::<A>();
    }
}

/// Fake registry. Used to count registered messages by envelope.
#[derive(Default)]
pub struct MarkerTransportRegistry {
    /// Number of message registrations seen so far.
    pub registrations_count: usize,
}

impl TransportRegistry for MarkerTransportRegistry {
    fn register_message<A, M>(&mut self)
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        self.registrations_count += 1;
    }
}
