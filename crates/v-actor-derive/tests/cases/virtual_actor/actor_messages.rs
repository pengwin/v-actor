use v_actor_derive::Message;
use v_actor_derive::VirtualActor;

use v_actor::async_runtime::TokioRuntime;

#[derive(Message)]
pub struct MessageA;

#[derive(Message)]
pub struct MessageB;

#[derive(VirtualActor)]
#[message(MessageA)]
#[message(MessageB)]
pub struct Test {
    name: &'static str,
    bitmask: u16,
}

fn main() {
    use ::v_actor::context::MessageContext;
    use ::v_actor::message::MessageEnvelope;
    use ::v_actor::prelude::VirtualActor;

    let message_a: MessageContext<TokioRuntime, MessageA> = MessageA.into();
    let message_b: MessageContext<TokioRuntime, MessageB> = MessageB.into();

    let envelope_a = <Test as VirtualActor>::Envelope::<TokioRuntime>::from((message_a, None));
    let envelope_b = <Test as VirtualActor>::Envelope::<TokioRuntime>::from((message_b, None));

    assert_eq!(
        envelope_a.message_name().to_string(),
        "MessageA".to_string()
    );
    assert_eq!(
        envelope_b.message_name().to_string(),
        "MessageB".to_string()
    );
}
