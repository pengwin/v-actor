use std::time::Duration;

use rstest::{fixture, rstest};

use test_log::test;

use v_core::actor::DefaultActorFactory;
use v_runtime::{NodeName, VRuntimeBuilder, name_literal};

use crate::test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    simple_actor::SimpleActor,
    test_actor::{TestActorFactory, TestMessage, TestVirtualActor},
};

/// Upper bound for the graceful shutdown that ends a test. Shutdown returns as soon as the
/// actors have stopped, so the bound only decides when a stuck shutdown is reported; a tight
/// one fails whenever the machine is busy.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

static TEST_NODE_NAME: NodeName = name_literal!("test_node");

#[fixture]
fn runtime_builder() -> VRuntimeBuilder {
    VRuntimeBuilder::default()
}

#[rstest]
#[test(tokio::test)]
async fn builder_should_build_runtime(
    runtime_builder: VRuntimeBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange

    // act
    let runtime = runtime_builder.build(TEST_NODE_NAME.clone());

    // assert

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn builder_should_register_default_actor(
    runtime_builder: VRuntimeBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange

    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build(TEST_NODE_NAME.clone());
    let runtime_ref = runtime.weak();

    // assert
    let addr = runtime_ref.local_addr::<DefaultVirtualActor>(&())?;
    addr.send_local(().into()).await?;

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn builder_should_register_actor(
    runtime_builder: VRuntimeBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory::default())
        })
        .build(TEST_NODE_NAME.clone());
    let runtime_ref = runtime.weak();

    // assert
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    let res = addr.send_local(TestMessage { value: 10 }.into()).await?;
    assert_eq!(res, 20);

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn builder_should_register_factory_fn(
    runtime_builder: VRuntimeBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(SimpleActor::new)
        })
        .build(TEST_NODE_NAME.clone());
    let runtime_ref = runtime.weak();

    // assert
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    let res = addr.send_local(TestMessage { value: 10 }.into()).await?;
    assert_eq!(res, 20);

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn builder_should_register_factory_async_fn(
    runtime_builder: VRuntimeBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register_async_factory(|id, _| async move { Ok(SimpleActor::new(id)) })
        })
        .build(TEST_NODE_NAME.clone());
    let runtime_ref = runtime.weak();

    // assert
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    let res = addr.send_local(TestMessage { value: 10 }.into()).await?;
    assert_eq!(res, 20);

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test]
fn builder_mt_rt() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // arrange
    let tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()?;

    // act

    // assert
    tokio_rt.block_on(async {
        let runtime_builder = VRuntimeBuilder::default();
        let runtime = runtime_builder
            .with_executor("test_executor", |builder| {
                builder.register(TestActorFactory::default())
            })
            .build(TEST_NODE_NAME.clone());
        let runtime_ref = runtime.weak();

        let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

        let task = tokio::spawn(async move {
            let res = addr.send_local(TestMessage { value: 10 }.into()).await?;

            Result::<u8, Box<dyn std::error::Error + Send + Sync>>::Ok(res)
        });

        let res = task.await??;

        assert_eq!(res, 20);

        Result::<(), Box<dyn std::error::Error + Send + Sync>>::Ok(())
    })?;

    Ok(())
}
