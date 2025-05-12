use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;

use crate::{
    context::{MessageContext, RequestContext},
    transport::{MarkerTransportRegistry, RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::super::{MessageName, Responder};

/// Envelope for messages for an actor.
pub trait MessageEnvelope<R: AsyncRuntime>: Send {
    /// The name of the message
    fn message_name(&self) -> MessageName;

    /// The set of supported messages which can be wrapped in this envelope.
    fn supported_messages() -> HashSet<MessageName>;

    /// Request context
    fn request_context(&self) -> &RequestContext<R>;

    /// Register remote available messages in the transport
    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>;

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
        A: VirtualActor<Envelope<R> = Self>,
        T: RemoteActorAddr<R, A>;

    /// Check if envelope has any remote messages.
    #[must_use]
    fn has_remote_messages<A: VirtualActor<Envelope<R> = Self>>() -> bool {
        let mut marker = MarkerTransportRegistry::<R>::default();
        marker = Self::register_remotes::<_, A>(marker);
        marker.registrations_count > 0
    }
}

/// Envelope tuple for messages and responder.
pub type EnvelopeTuple<R, M> = (MessageContext<R, M>, Option<Responder<R, M>>);
