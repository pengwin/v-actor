use v_actor_derive::Message;
use v_actor_derive::VirtualActor;

use v_actor::async_runtime::TokioRuntime;

#[derive(Message)]
pub struct MessageA;

#[derive(Message, serde::Serialize, serde::Deserialize)]
pub struct RemoteMessageA;

#[derive(Message, serde::Serialize, serde::Deserialize)]
pub struct RemoteMessageB;

#[derive(VirtualActor)]
#[message(MessageA)]
#[remote_message(RemoteMessageA)]
#[remote_message(RemoteMessageB)]
pub struct Test;

pub struct TesterTransportRegistry {
    message_a: bool,
    message_b: bool,
}

impl Default for TesterTransportRegistry {
    fn default() -> Self {
        Self {
            message_a: false,
            message_b: false,
        }
    }
}

impl ::v_actor::transport::TransportRegistry<TokioRuntime> for TesterTransportRegistry {
    fn register<A, M>(self) -> Self
    where
        A: ::v_actor::prelude::VirtualActor,
        M: ::v_actor::prelude::Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<TokioRuntime>: ::v_actor::message::FromMessage<TokioRuntime, M>,
    {
        Self {
            message_a: self.message_a
                || std::any::TypeId::of::<M>() == std::any::TypeId::of::<RemoteMessageA>(),
            message_b: self.message_b
                || std::any::TypeId::of::<M>() == std::any::TypeId::of::<RemoteMessageB>(),
        }
    }
}

fn main() {
    use ::v_actor::context::MessageContext;
    use ::v_actor::message::MessageEnvelope;
    use ::v_actor::prelude::VirtualActor;

    let message_a: MessageContext<TokioRuntime, MessageA> = MessageA.into();
    let remote_message_a: MessageContext<TokioRuntime, RemoteMessageA> = RemoteMessageA.into();
    let remote_message_b: MessageContext<TokioRuntime, RemoteMessageB> = RemoteMessageB.into();

    let envelope_a = <Test as VirtualActor>::Envelope::<TokioRuntime>::from((message_a, None));
    let envelope_remote_a =
        <Test as VirtualActor>::Envelope::<TokioRuntime>::from((remote_message_a, None));
    let envelope_remote_b =
        <Test as VirtualActor>::Envelope::<TokioRuntime>::from((remote_message_b, None));

    assert_eq!(
        envelope_a.message_name().to_string(),
        "MessageA".to_string()
    );
    assert_eq!(
        envelope_remote_a.message_name().to_string(),
        "RemoteMessageA".to_string()
    );
    assert_eq!(
        envelope_remote_b.message_name().to_string(),
        "RemoteMessageB".to_string()
    );

    let mut registry = TesterTransportRegistry::default();
    registry =
        <Test as VirtualActor>::Envelope::<TokioRuntime>::register_remotes::<_, Test>(registry);

    assert!(&registry.message_a);
    assert!(&registry.message_b);
}
