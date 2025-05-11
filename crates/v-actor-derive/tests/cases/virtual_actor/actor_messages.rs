use v_actor_derive::VirtualActor;
use v_actor_derive::Message;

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
    use ::v_actor::prelude::VirtualActor;
    use ::v_actor::message::MessageEnvelope;

    
    let envelope_a = <Test as VirtualActor>::Envelope::<TokioRuntime>::from((MessageA, None));
    let envelope_b = <Test as VirtualActor>::Envelope::<TokioRuntime>::from((MessageB, None));
    
    assert_eq!(envelope_a.message_name().to_string(), "MessageA".to_string());
    assert_eq!(envelope_b.message_name().to_string(), "MessageB".to_string());
}