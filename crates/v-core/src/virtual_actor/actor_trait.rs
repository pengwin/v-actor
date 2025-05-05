use super::{ActorId, ActorName};
use crate::{message::Envelope, transport::TransportRegistry};
use v_async_runtime::AsyncRuntime;

/// Virtual actor represents an interface or contract of an actor.
/// It defines name, id type and envelope type which actor can handle.
pub trait VirtualActor: Sized + 'static {
    /// The type of the actor Id
    type Id: ActorId;
    /// The name of actor kind
    fn name() -> ActorName;
    /// The type of the envelope
    /// which can be used to send messages to the actor.
    type Envelope<R: AsyncRuntime>: Envelope<R>;

    /// Register remote available messages in the transport
    fn register_remotes<R: AsyncRuntime, T: TransportRegistry<R, Self>>(t: T) -> T {
        Self::Envelope::<R>::register_remotes::<T, Self>(t)
    }
}
