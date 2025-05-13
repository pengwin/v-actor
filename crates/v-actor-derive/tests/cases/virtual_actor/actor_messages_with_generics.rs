use v_actor_derive::VirtualActor;

pub struct MessageA<T: Send + Sync> {
    value: T,
}

impl<T: Send + Sync> v_actor::prelude::Message for MessageA<T> {
    type Result = ();
    fn name() -> v_actor::prelude::MessageName {
        v_actor::prelude::MessageName::new("MessageA")
    }
}

pub struct MessageB<T: Send + Sync> {
    value: T,
}

impl<T: Send + Sync> v_actor::prelude::Message for MessageB<T> {
    type Result = ();
    fn name() -> v_actor::prelude::MessageName {
        v_actor::prelude::MessageName::new("MessageB")
    }
}

mod mod_with_messages {
    pub struct MessageC<T: Send + Sync> {
        pub value: T,
    }

    impl<T: Send + Sync> v_actor::prelude::Message for MessageC<T> {
        type Result = ();
        fn name() -> v_actor::prelude::MessageName {
            v_actor::prelude::MessageName::new("MessageC")
        }
    }
}

use mod_with_messages::MessageC;

#[derive(VirtualActor)]
#[message(MessageA<u32>)]
#[message(MessageB<u32>)]
#[message(MessageC<Result<u32, u32>>)]
pub struct Test {
    name: &'static str,
    bitmask: u16,
}

fn main() {
    use ::v_actor::prelude::MessageEnvelope;
    use ::v_actor::prelude::VirtualActor;
    use ::v_actor::context::MessageContext;

    let message_a: MessageContext<MessageA<u32>> = MessageA { value: 0_u32 }.into();
    let message_b: MessageContext<MessageB<u32>> = MessageB { value: 10_u32 }.into();
    let message_c: MessageContext<MessageC<Result<u32, u32>>> =
        MessageC::<Result<u32, u32>> { value: Ok(10_u32) }.into();

    let envelope_a = <Test as VirtualActor>::Envelope::from((message_a, None));
    let envelope_b = <Test as VirtualActor>::Envelope::from((message_b, None));
    let envelope_c = <Test as VirtualActor>::Envelope::from((message_c, None));

    assert_eq!(
        envelope_a.message_name().to_string(),
        "MessageA".to_string()
    );
    assert_eq!(
        envelope_b.message_name().to_string(),
        "MessageB".to_string()
    );
    assert_eq!(
        envelope_c.message_name().to_string(),
        "MessageC".to_string()
    );
}
