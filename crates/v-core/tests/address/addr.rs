use googletest::assert_that;
use googletest::prelude::eq;
use rstest::{fixture, rstest};
use test_log::test;

use v_core::actor::Actor;
use v_core::actor::ActorParameters;
use v_core::address::ActorAddress;
use v_core::executor::ExecutorName;
use v_core::executor::registry::ExecutorRegistry;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::single_threaded::SingleThreadedExecutorParams;

use v_core::actor::ActorRunnerParameters;
use v_core::registry::RegistryBuilder;
use v_core::registry::VirtualActorRegistry;
use v_core::runtime::RuntimeConfig;
use v_core::runtime::Runtime;

use crate::actors::test_actor::{IncrementMessage, TestMessage};
use crate::actors::test_actor::{TestActor, TestActorFactory, TestVirtualActor};

#[fixture]
fn executor_name() -> ExecutorName {
    "test_executor".into()
}

#[fixture]
fn executor_registry(executor_name: ExecutorName) -> ExecutorRegistry {
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    ExecutorRegistryBuilder::default().register(params).build()
}

#[fixture]
fn actor_registry(executor_name: ExecutorName) -> VirtualActorRegistry {
    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );
    RegistryBuilder::default()
        .register_with_parameters(executor_name, params, None)
        .build()
}

#[fixture]
fn runtime(
    executor_registry: ExecutorRegistry,
    actor_registry: VirtualActorRegistry,
) -> Runtime {
    Runtime::new(
        tracing::Span::none(),
        RuntimeConfig::default(),
        actor_registry,
        executor_registry,
    )
}

#[rstest]
#[test(tokio::test)]
async fn should_be_created_from_runtime_ref(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // setup instance
    let addr = ActorAddress::new(runtime_ref.local_addr::<TestVirtualActor>(&42)?);
    addr.dispatch(IncrementMessage.into()).await?;

    // act
    let addr = runtime_ref.addr::<TestVirtualActor>(&42).await?;
    let res = addr.send(IncrementMessage.into()).await?;

    // assert
    assert_that!(res, eq(2));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_name_of_actor(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let addr = ActorAddress::new(runtime_ref.local_addr::<TestVirtualActor>(&42)?);
    addr.send(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_eq!(addr.name(), Some(<TestActor as Actor>::name()));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_send_message(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let addr = ActorAddress::new(runtime_ref.local_addr::<TestVirtualActor>(&42)?);

    let res = addr.send(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_that!(
        addr.name().as_ref(),
        eq(Some(&<TestActor as Actor>::name()))
    );
    assert_that!(res, eq(10));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_dispatch_message(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let addr = ActorAddress::new(runtime_ref.local_addr::<TestVirtualActor>(&42)?);

    addr.dispatch(IncrementMessage.into()).await?;
    addr.dispatch(IncrementMessage.into()).await?;
    let state = addr.send(IncrementMessage.into()).await?;

    // assert
    assert_eq!(state, 3);

    Ok(())
}
