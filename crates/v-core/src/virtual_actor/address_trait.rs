use std::{
    pin::{Pin, pin},
    task::{Context, Poll},
};

use v_async_runtime::AsyncRuntime;

use crate::{utils::BoxedSendFuture, virtual_actor::ActorAddressError};

use super::{ActorName, VirtualActor};

/// Trait for [`VirtualActor`] address
pub trait VirtualActorAddress<R: AsyncRuntime, A: VirtualActor>: Send + Sync {
    /// Returns the actor name.
    fn name(&self) -> Option<ActorName>;

    /// Returns the actor ID.
    fn id(&self) -> &A::Id;

    /// Sends an envelope to the actor.
    fn send_envelope(&self, envelope: A::Envelope<R>) -> EnvelopeSendFuture;
}

/// A future that resolves to the result of sending an envelope to an actor.
pub struct EnvelopeSendFuture {
    inner_fut: BoxedSendFuture<'static, Option<Result<(), ActorAddressError>>>,
}

impl EnvelopeSendFuture {
    /// Creates a new [`EnvelopeFuture`].
    pub fn new<F>(fut: F) -> Self
    where
        F: Future<Output = Option<Result<(), ActorAddressError>>> + Send + 'static,
    {
        let inner_fut = Box::pin(fut);
        Self { inner_fut }
    }
}

impl Future for EnvelopeSendFuture {
    type Output = Option<Result<(), ActorAddressError>>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        pin!(&mut self.inner_fut).poll(cx)
    }
}
