use v_actor::async_runtime::TokioRuntime;
use v_actor::prelude::AsyncRuntime;

use v_actor_derive::Message;
use v_actor_derive::VirtualActor;

#[derive(Message)]
pub struct MessageA {
    a: u32,
}

#[derive(Message)]
pub struct MessageB {
    b: u32,
}

#[derive(VirtualActor)]
#[message(MessageA)]
#[message(MessageB)]
pub struct Test {
    name: &'static str,
    bitmask: u16,
}

struct LocalTest {
    state: u32,
}

#[derive(Clone)]
struct LocalTestFactory;

impl<R: AsyncRuntime> ::v_actor::prelude::ActorFactory<R> for LocalTestFactory {
    type Actor = LocalTest;

    async fn create(
        &self,
        _: ::v_actor::prelude::ActorId<R, Self::Actor>,
        _: &::v_actor::prelude::Context<R>,
    ) -> Result<Self::Actor, ::v_actor::prelude::errors::ActorFactoryError> {
        Ok(Self::Actor{
            state: 0,
        })
    }
}

use v_actor::actor::Actor;
use v_actor::prelude::MessageHandler;

impl<R: AsyncRuntime> Actor<R> for LocalTest {
    type VirtualActor = Test;
    fn name() -> ::v_actor::prelude::ActorName {
        ::v_actor::prelude::actor_name_literal!(stringify!(LocalTest))
    }
}

impl<R: AsyncRuntime> MessageHandler<R, MessageA> for LocalTest {
    async fn handle(&mut self, message: ::v_actor::prelude::MessageContext<R, MessageA>, _: &::v_actor::prelude::ActorContext<R, Test>) {
        self.state += message.message.a;
    }
}

impl<R: AsyncRuntime> MessageHandler<R, MessageB> for LocalTest {
    async fn handle(&mut self, message: ::v_actor::prelude::MessageContext<R, MessageB>, _: &::v_actor::prelude::ActorContext<R, Test>) {
        self.state += message.message.b;
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use ::v_actor::message::HandleBy;
    use ::v_actor::executor::registry::ExecutorRegistryBuilder;
    use ::v_actor::context::RuntimeContext;
    use ::v_actor::registry::RegistryBuilder;
    use ::v_actor::actor::ActorParameters;
    use ::v_actor::context::ActorContext;
    use ::v_actor::mailbox::new_mailbox;
    use ::v_actor::context::MessageContext;

    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, _) = new_mailbox::<TokioRuntime, Test>(10);

    let actor_ctx = ActorContext::<TokioRuntime, Test>::new(&(), ctx, &tx);

    let message_a: MessageContext<TokioRuntime, MessageA> = MessageA { a: 10 }.into();
    let envelope_a =
        <Test as v_actor::prelude::VirtualActor>::Envelope::<TokioRuntime>::from((message_a, None));

    let message_b: MessageContext<TokioRuntime, MessageB> = MessageB { b: 32 }.into();
    let envelope_b =
        <Test as v_actor::prelude::VirtualActor>::Envelope::<TokioRuntime>::from((message_b, None));

    let mut local = LocalTest { state: 0 };

    futures_lite::future::block_on(envelope_a.handle_by(&mut local, &actor_ctx))?;
    futures_lite::future::block_on(envelope_b.handle_by(&mut local, &actor_ctx))?;

    assert_eq!(local.state, 42);

    Ok(())
}
