//! This module contains the registry for actors.

mod errors;

mod actor_activator;
mod actor_registry;
mod any_activator;
mod registry_builder;
mod virtual_actor_registry;

pub use errors::ActorActivationError;
pub use registry_builder::RegistryBuilder;
pub use virtual_actor_registry::VirtualActorRegistry;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use v_async_runtime::AsyncRuntime;
    use v_tokio_runtime::TokioRuntime;

    use crate::actor::{Actor, ActorFactory, ActorWithId};
    use crate::actor_runner::ActorRunnerParameters;
    use crate::executor::Executor;
    use crate::executor::SingleThreadedExecutor;
    use crate::message::{Envelope, FromMessage, HandleBy, Message, MessageHandler};
    use crate::registry::RegistryBuilder;
    use crate::runtime::{ActorContext, RuntimeContext};
    use crate::utils::{PromiseError, PromiseResolver};
    use crate::virtual_actor::VirtualActor;

    struct TestMessage {
        value: u8,
    }

    impl Message for TestMessage {
        type Result = u8;

        fn name() -> crate::message::MessageName {
            stringify!(TestMessage)
        }
    }

    struct TestEnvelope<R: AsyncRuntime> {
        result: Option<PromiseResolver<R, u8>>,
        message: TestMessage,
    }

    impl<R: AsyncRuntime> Envelope<R> for TestEnvelope<R> {
        fn message_name(&self) -> crate::message::MessageName {
            "TestMessage"
        }

        fn supported_messages() -> std::collections::HashSet<crate::message::MessageName> {
            let mut res = HashSet::new();
            res.insert("TestMessage");
            res
        }
    }

    impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
    where
        R: AsyncRuntime,
        LA: Actor<R> + MessageHandler<R, TestMessage>,
        <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
    {
        async fn handle_by(
            self,
            actor: &mut LA,
            ctx: &ActorContext<R>,
        ) -> Result<(), PromiseError> {
            let res = actor.handle(self.message, ctx).await;
            if let Some(sender) = self.result {
                sender.resolve(res)?;
            }
            Ok(())
        }
    }

    impl<R: AsyncRuntime> FromMessage<R, TestMessage> for TestEnvelope<R> {
        fn from_message(message: TestMessage, result: Option<PromiseResolver<R, u8>>) -> Self {
            Self { result, message }
        }
    }

    struct TestVirtualActor;

    impl VirtualActor for TestVirtualActor {
        type Id = u8;

        fn name() -> crate::virtual_actor::ActorName {
            stringify!(TestVirtualActor)
        }

        type Envelope<R: AsyncRuntime> = TestEnvelope<R>;
    }

    struct TestActor {
        id: u8,
    }

    impl<R: AsyncRuntime> ActorWithId<R, u8> for TestActor {
        fn id(&self) -> &u8 {
            &self.id
        }
    }

    impl<R: AsyncRuntime> Actor<R> for TestActor {
        type VirtualActor = TestVirtualActor;

        type Factory = TestActorFactory;

        fn name() -> crate::virtual_actor::ActorName {
            stringify!(TestActor)
        }
    }

    impl<R: AsyncRuntime> MessageHandler<R, TestMessage> for TestActor {
        async fn handle(
            &mut self,
            message: TestMessage,
            _: &ActorContext<R>,
        ) -> <TestMessage as Message>::Result {
            message.value * 2
        }
    }

    #[derive(Clone)]
    struct TestActorFactory;

    impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
        type Actor = TestActor;

        async fn create(&self, id: crate::actor::ActorId<R, Self::Actor>) -> Self::Actor {
            TestActor { id }
        }
    }

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn test_registry_contains() {
        let ctx = RuntimeContext::default();
        let mut executor =
            SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
        let (handle, _) = executor
            .start(&ctx)
            .await
            .expect("Failed to start executor");

        let params = ActorRunnerParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

        let registry = RegistryBuilder::<TokioRuntime>::default()
            .register_with_parameters(&handle, params)
            .build();

        assert!(registry.contains::<TestVirtualActor>());
        drop(ctx);
    }

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn test_registry_addr() {
        let ctx = RuntimeContext::default();
        let mut executor =
            SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
        let (handle, _) = executor
            .start(&ctx)
            .await
            .expect("Failed to start executor");

        let params = ActorRunnerParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

        let registry = RegistryBuilder::<TokioRuntime>::default()
            .register_with_parameters(&handle, params)
            .build();

        let addr = registry
            .addr::<TestVirtualActor>(42)
            .await
            .expect("Failed to get actor address");

        let res = addr
            .send(TestMessage { value: 5 })
            .await
            .expect("Failed to send message");

        assert_eq!(res, 10);
        drop(ctx);
    }
}
