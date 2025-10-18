use crate::prelude::{RuntimeRef, TransportEndpoint, TransportRegistry};

/// Server transport
pub trait ServerTransport: TransportRegistry {
    /// Final transport form with runtime attached
    type WithRuntime;

    /// Endpoints exposed by the server transport
    fn endpoints(&self) -> &[TransportEndpoint];

    /// Finalize the transport with the given runtime
    fn with_runtime(self, runtime_ref: &RuntimeRef) -> Self::WithRuntime;
}

/// A zero server transport that does nothing
pub struct ZeroServerTransport;

impl TransportRegistry for ZeroServerTransport {
    fn register_message<A, M>(&mut self)
    where
        A: crate::prelude::VirtualActor,
        M: crate::prelude::Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: crate::message::FromMessage<M>,
    {
        // do nothing
    }
}

impl ServerTransport for ZeroServerTransport {
    type WithRuntime = Self;

    fn endpoints(&self) -> &[TransportEndpoint] {
        &[]
    }

    fn with_runtime(self, _: &RuntimeRef) -> Self::WithRuntime {
        self
    }
}
