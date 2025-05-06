use std::{
    marker::PhantomData,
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
    fn send_envelope<'a>(&'a self, envelope: A::Envelope<R>) -> EnvelopeFuture<'a, R, A>
    where
        A::Envelope<R>: 'a,
        Self: 'a;
}

/// A future that resolves to the result of sending an envelope to an actor.
pub struct EnvelopeFuture<'a, R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    _r: PhantomData<fn(R) -> R>,
    _a: PhantomData<fn(A) -> A>,
    inner_fut: BoxedSendFuture<'a, Option<Result<(), ActorAddressError>>>,
}

impl<'a, R, A> EnvelopeFuture<'a, R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new [`EnvelopeFuture`].
    pub fn new<F>(fut: F) -> Self
    where
        F: Future<Output = Option<Result<(), ActorAddressError>>> + Send + 'a,
    {
        let inner_fut = Box::pin(fut);
        EnvelopeFuture::<R, A> {
            _r: PhantomData,
            _a: PhantomData,
            inner_fut,
        }
    }
}

impl<R, A> Future for EnvelopeFuture<'_, R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    type Output = Option<Result<(), ActorAddressError>>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        pin!(&mut self.inner_fut).poll(cx)
    }
}
