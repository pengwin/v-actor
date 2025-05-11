mod from_message_trait;
mod handle_by_trait;

use std::{collections::HashSet, future};

use v_async_runtime::AsyncRuntime;

use crate::{
    transport::{MarkerTransportRegistry, RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{Message, MessageName, Responder};

pub use from_message_trait::FromMessage;
pub use handle_by_trait::HandleBy;

/// Envelope for messages for an actor.
pub trait MessageEnvelope<R: AsyncRuntime>: Send {
    /// The name of the message
    fn message_name(&self) -> MessageName;

    /// The set of supported messages which can be wrapped in this envelope.
    fn supported_messages() -> HashSet<MessageName>;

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
pub type EnvelopeTuple<R, M> = (M, Option<Responder<R, M>>);

/// Default envelope implementation as placeholder for envelope.
pub struct DefaultEnvelope<R: AsyncRuntime>(EnvelopeTuple<R, ()>);

impl<R: AsyncRuntime> MessageEnvelope<R> for DefaultEnvelope<R> {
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
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t.register::<A, ()>()
    }

    fn try_handle_by_remote<A: VirtualActor, T: RemoteActorAddr<R, A>>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>> {
        future::ready(None)
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, ()>> for DefaultEnvelope<R> {
    fn from(value: EnvelopeTuple<R, ()>) -> Self {
        Self((value.0, value.1))
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, ()>> for DefaultEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, ()>, Self::Error> {
        Ok((self.0.0, self.0.1))
    }
}
