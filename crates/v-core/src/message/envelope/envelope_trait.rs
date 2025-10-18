use std::collections::HashSet;

use crate::{
    context::{MessageContext, RequestContext},
    transport::{MarkerTransportRegistry, RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::super::{MessageName, Responder};

/// Envelope for messages for an actor.
pub trait MessageEnvelope: Send {
    /// The name of the message
    fn message_name(&self) -> MessageName;

    /// The set of supported messages which can be wrapped in this envelope.
    fn supported_messages() -> HashSet<MessageName>;

    /// Request context
    fn request_context(&self) -> &RequestContext;

    /// Register remote available messages in the transport
    fn register_remotes<T, A>(_: &mut T)
    where
        T: TransportRegistry,
        A: VirtualActor<Envelope = Self>,
    {
        // Default implementation does nothing
    }

    /// Try to handle the envelope by the transport.
    ///
    /// # Errors
    ///
    /// Returns self if envelope doesn't contain a message which can be send to transport.
    fn try_handle_by_remote<A, T>(
        self,
        remote: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>> + Send
    where
        A: VirtualActor<Envelope = Self>,
        T: RemoteActorAddr<A>;

    /// Check if envelope has any remote messages.
    #[must_use]
    fn has_remote_messages<A: VirtualActor<Envelope = Self>>() -> bool {
        let mut marker = MarkerTransportRegistry::default();
        Self::register_remotes::<_, A>(&mut marker);
        marker.registrations_count > 0
    }
}

/// Envelope tuple for messages and responder.
pub type EnvelopeTuple<M> = (MessageContext<M>, Option<Responder<M>>);
