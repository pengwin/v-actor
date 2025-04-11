use v_runtime::VRuntimeBuilder;
use v_tokio_runtime::TokioRuntime;

use crate::actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{TestActorFactory, TestMessage, TestVirtualActor},
};

#[tokio::test]
async fn builder_should_build_runtime() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();

    // act
    let runtime = runtime_builder.build();

    // assert

    // cleanup
    drop(runtime);

    Ok(())
}

#[tokio::test]
async fn builder_should_register_default_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();

    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register::<DefaultActor>()
        })
        .build();

    // assert
    let addr = runtime.addr::<DefaultVirtualActor>(())?;
    addr.send(()).await?;

    // cleanup
    drop(runtime);

    Ok(())
}

#[tokio::test]
async fn builder_should_register_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register_with_factory(TestActorFactory)
        })
        .build();

    // assert
    let addr = runtime.addr::<TestVirtualActor>(42)?;
    let res = addr.send(TestMessage { value: 10 }).await?;
    assert_eq!(res, 20);

    // cleanup
    drop(runtime);

    Ok(())
}
