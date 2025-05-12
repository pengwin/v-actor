use super::{ActorId, ActorName};
use crate::message::MessageEnvelope;
use v_async_runtime::AsyncRuntime;

/// Virtual actor represents an interface or contract of an actor.
/// It defines name, id type and envelope type which actor can handle.
pub trait VirtualActor: 'static {
    /// The type of the actor Id
    type Id: ActorId;
    /// The name of actor kind
    fn name() -> ActorName;
    /// The type of the envelope
    /// which can be used to send messages to the actor.
    type Envelope<R: AsyncRuntime>: MessageEnvelope<R>;
}
