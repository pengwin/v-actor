use std::sync::Arc;

use googletest::assert_that;
use googletest::prelude::eq;
use test_log::test;

use v_core::actor::Actor;
use v_core::actor::ActorParameters;
use v_core::address::ActorAddress;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::executor::{ExecutorName, name_literal};

use v_core::actor::ActorRunnerParameters;
use v_core::context::RuntimeContext;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::{IncrementMessage, TestMessage};
use crate::actors::test_actor::{TestActor, TestActorFactory, TestVirtualActor};
use crate::test_handle::TestRuntimeHandle;

static EXECUTOR_NAME: ExecutorName = name_literal!("test_executor");

#[test(tokio::test)]
async fn should_be_created_from_runtime_context() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::default().register(params).build();

    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let ctx = RuntimeContext::new(&handle);

    // setup instance
    let addr = ActorAddress::new(ctx.local_addr::<TestVirtualActor>(&42)?);
    addr.dispatch(IncrementMessage.into()).await?;

    // act
    let addr = ctx.addr::<TestVirtualActor>(&42).await?;
    let res = addr.send(IncrementMessage.into()).await?;

    // assert
    assert_that!(res, eq(2));

    // cleanup
    drop(ctx);
    handle.cleanup().await;
    Ok(())
}

#[test(tokio::test)]
async fn should_return_name_of_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = SingleThreadedExecutorParams {
        name: executor_name.into(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::default().register(params).build();

    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::default()
        .register_with_parameters(executor_name, params, None)
        .build();

    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let ctx = RuntimeContext::new(&handle);

    // act
    let addr = ActorAddress::new(ctx.local_addr::<TestVirtualActor>(&42)?);
    addr.send(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_eq!(addr.name(), Some(<TestActor as Actor>::name()));

    // cleanup
    handle.cleanup().await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_send_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = SingleThreadedExecutorParams {
        name: executor_name.into(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::default().register(params).build();

    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::default()
        .register_with_parameters(executor_name, params, None)
        .build();

    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let ctx = RuntimeContext::new(&handle);

    // act
    let addr = ActorAddress::new(ctx.local_addr::<TestVirtualActor>(&42)?);

    let res = addr.send(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_that!(
        addr.name().as_ref(),
        eq(Some(&<TestActor as Actor>::name()))
    );
    assert_that!(res, eq(10));

    // cleanup
    handle.cleanup().await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_dispatch_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::default().register(params).build();

    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let ctx = RuntimeContext::new(&handle);

    // act
    let addr = ActorAddress::new(ctx.local_addr::<TestVirtualActor>(&42)?);

    addr.dispatch(IncrementMessage.into()).await?;
    addr.dispatch(IncrementMessage.into()).await?;
    let state = addr.send(IncrementMessage.into()).await?;

    // assert
    assert_eq!(state, 3);

    // cleanup
    handle.cleanup().await;
    drop(ctx);
    Ok(())
}
