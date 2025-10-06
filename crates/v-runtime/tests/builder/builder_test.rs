use std::time::Duration;

use test_log::test;

use v_core::actor::DefaultActorFactory;
use v_core::context::Handle;
use v_runtime::{NodeName, VRuntimeBuilder, name_literal};

use crate::test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    simple_actor::SimpleActor,
    test_actor::{TestActorFactory, TestMessage, TestVirtualActor},
};

static TEST_NODE_NAME: NodeName = name_literal!("test_node");

#[test(tokio::test)]
async fn builder_should_build_runtime() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::default();

    // act
    let runtime = runtime_builder.build(TEST_NODE_NAME.clone());

    // assert

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn builder_should_register_default_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::default();

    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build(TEST_NODE_NAME.clone());
    let ctx = runtime.create_context();

    // assert
    let addr = ctx.local_addr::<DefaultVirtualActor>(&())?;
    addr.send_local(().into()).await?;

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(ctx);
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn builder_should_register_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::default();
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory::default())
        })
        .build(TEST_NODE_NAME.clone());
    let ctx = runtime.create_context();

    // assert
    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    let res = addr.send_local(TestMessage { value: 10 }.into()).await?;
    assert_eq!(res, 20);

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(ctx);
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn builder_should_register_factory_fn() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::default();
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(SimpleActor::new)
        })
        .build(TEST_NODE_NAME.clone());
    let ctx = runtime.create_context();

    // assert
    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    let res = addr.send_local(TestMessage { value: 10 }.into()).await?;
    assert_eq!(res, 20);

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(ctx);
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn builder_should_register_factory_async_fn() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::default();
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register_async_factory(|id, _| async move { Ok(SimpleActor::new(id)) })
        })
        .build(TEST_NODE_NAME.clone());
    let ctx = runtime.create_context();

    // assert
    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    let res = addr.send_local(TestMessage { value: 10 }.into()).await?;
    assert_eq!(res, 20);

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(ctx);
    drop(runtime);

    Ok(())
}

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
        let ctx = runtime.create_context();

        let addr = ctx.local_addr::<TestVirtualActor>(&42)?;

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
