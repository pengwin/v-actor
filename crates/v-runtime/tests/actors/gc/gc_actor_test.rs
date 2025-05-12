use std::{sync::atomic::Ordering, time::Duration};

use googletest::prelude::{assert_that, contains_each, eq};
use test_log::test;

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters, DefaultActorFactory},
    context::RequestContext,
    registry::ActorActivationError,
};
use v_runtime::{VRuntimeBuilder, actors::gc::GcAddrProvider};
use v_tokio_runtime::TokioRuntime;

use crate::test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{IncrementMessage, TestActorFactory, TestMessage, TestVirtualActor},
};

#[test(tokio::test)]
async fn should_register_gc_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory::default())
        })
        .build("test_node");

    let request_ctx = RequestContext::<TokioRuntime>::default();

    // assert
    let addr = runtime.gc_addr::<TestVirtualActor>()?;
    let res = addr.get_stats(&request_ctx).await?;
    assert!(res.is_empty());

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn should_not_register_gc_actor_if_idle_timeout_not_specified()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();

    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(
                ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
                    ActorParameters {
                        idle_timeout: None,
                        ..ActorParameters::default()
                    },
                    TestActorFactory::default(),
                ),
            )
        })
        .build("test_node");

    // assert
    let res = runtime.gc_addr::<TestVirtualActor>();
    match res {
        Err(ActorActivationError::ActorNotFound(_)) => {}
        _ => panic!("Expected ActorNotActivated error"),
    }

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn should_not_register_gc_actor_if_gc_period_not_specified()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();

    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(
                ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
                    ActorParameters {
                        gc_period: None,
                        ..ActorParameters::default()
                    },
                    TestActorFactory::default(),
                ),
            )
        })
        .build("test_node");

    // assert
    let res = runtime.gc_addr::<TestVirtualActor>();
    match res {
        Err(ActorActivationError::ActorNotFound(_)) => {}
        _ => panic!("Expected ActorNotActivated error"),
    }

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn should_add_actor_to_gc() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory::default())
        })
        .build("test_node");

    let tets_addr = runtime.local_addr::<TestVirtualActor>(&42)?;
    tets_addr
        .send_local(TestMessage { value: 10 }.into())
        .await?;

    let request_ctx = RequestContext::<TokioRuntime>::default();

    // act
    let addr = runtime.gc_addr::<TestVirtualActor>()?;
    let res = addr.get_stats(&request_ctx).await?;
    let keys = res.keys().copied().collect::<Vec<_>>();

    // assert
    assert_that!(keys, contains_each![&42]);

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn should_update_actor_stats() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();
    let gc_period = Duration::from_millis(1);
    let parameters = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            idle_timeout: Some(Duration::from_millis(100)),
            gc_period: Some(gc_period),
            ..Default::default()
        },
        TestActorFactory::default(),
    );
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| builder.register(parameters))
        .build("test_node");

    let addr = runtime.gc_addr::<TestVirtualActor>()?;

    let request_ctx = RequestContext::<TokioRuntime>::default();

    let test_addr = runtime.local_addr::<TestVirtualActor>(&42)?;
    test_addr
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    tokio::time::sleep(gc_period * 2).await;
    let res_before = addr.get_stats(&request_ctx).await?;
    let data_before = res_before.get(&42).ok_or("Actor not found")?;
    test_addr
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    tokio::time::sleep(gc_period * 2).await;
    let res_after = addr.get_stats(&request_ctx).await?;
    let data_after = res_after.get(&42).ok_or("Actor not found")?;

    // act

    // assert
    assert_eq!(data_before.sent_counter, 1, "Before: sent_counter");
    assert_eq!(
        data_before.processed_counter, 1,
        "Before: processed_counter"
    );
    assert_eq!(data_after.sent_counter, 3, "After: sent_counter");
    assert_eq!(data_after.processed_counter, 3, "After: processed_counter");

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn should_update_actor_stats_multiple_actor_types() -> Result<(), Box<dyn std::error::Error>>
{
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();
    let gc_period = Duration::from_millis(1);
    let parameters = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            idle_timeout: Some(Duration::from_millis(100)),
            gc_period: Some(gc_period),
            ..Default::default()
        },
        TestActorFactory::default(),
    );
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder
                .register(parameters)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
        })
        .build("test_node");

    let gc_test = runtime.gc_addr::<TestVirtualActor>()?;
    let gc_default = runtime.gc_addr::<DefaultVirtualActor>()?;

    let test_addr_1 = runtime.local_addr::<TestVirtualActor>(&1)?;
    test_addr_1
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_1
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_1
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_1
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    let test_addr_2 = runtime.local_addr::<TestVirtualActor>(&2)?;
    test_addr_2
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_2
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_2
        .send_local(TestMessage { value: 10 }.into())
        .await?;

    let def_addr = runtime.local_addr::<DefaultVirtualActor>(&())?;
    def_addr.send_local(().into()).await?;
    def_addr.send_local(().into()).await?;
    tokio::time::sleep(gc_period * 2).await;
    let request_ctx = RequestContext::<TokioRuntime>::default();
    let res_test = gc_test.get_stats(&request_ctx).await?;
    let res_default = gc_default.get_stats(&request_ctx).await?;

    // act

    // assert
    assert_eq!(res_test.len(), 2, "TestActor count");
    assert_eq!(res_default.len(), 1, "DefaultActor count");

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
async fn should_stop_idle_actors() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_builder = VRuntimeBuilder::<TokioRuntime>::default();
    let idle_timeout = Duration::from_millis(1);
    let gc_period = idle_timeout / 100;

    let factory = TestActorFactory::default();
    let counters = factory.counters.clone();
    let drop_notifies = factory.drop_notifies.clone();

    let parameters = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            idle_timeout: Some(idle_timeout),
            gc_period: Some(gc_period),
            ..Default::default()
        },
        factory,
    );
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| builder.register(parameters))
        .build("test_node");

    let test_addr_1 = runtime.local_addr::<TestVirtualActor>(&1)?;
    let test_addr_2 = runtime.local_addr::<TestVirtualActor>(&2)?;

    // act
    test_addr_1.send_local(IncrementMessage.into()).await?;
    test_addr_1.send_local(IncrementMessage.into()).await?;
    let state_1_before = test_addr_1.send_local(IncrementMessage.into()).await?; // prepare state for actor 1

    test_addr_2.send_local(IncrementMessage.into()).await?;
    test_addr_2.send_local(IncrementMessage.into()).await?;
    let state_2_before = test_addr_2.send_local(IncrementMessage.into()).await?; // prepare state for actor 2

    drop_notifies
        .get(&1)
        .ok_or("Missing notify 1")?
        .notified()
        .await; // wait for actor 1 to drop
    drop_notifies
        .get(&2)
        .ok_or("Missing notify 2")?
        .notified()
        .await; // wait for actor 2 to drop
    let drop_count_1 = counters
        .get(&1)
        .ok_or("Missing counters 1")?
        .drop_counter
        .load(Ordering::Relaxed);
    let create_count_1 = counters
        .get(&1)
        .ok_or("Missing counters 1")?
        .created_counter
        .load(Ordering::Relaxed);
    let drop_count_2 = counters
        .get(&2)
        .ok_or("Missing drop counter 2")?
        .drop_counter
        .load(Ordering::Relaxed);
    let create_count_2 = counters
        .get(&2)
        .ok_or("Missing counters 1")?
        .created_counter
        .load(Ordering::Relaxed);

    let val_1_after = test_addr_1.send_local(IncrementMessage.into()).await?; // actor 1 should be recreated
    test_addr_2.send_local(IncrementMessage.into()).await?;
    let val_2_after = test_addr_2.send_local(IncrementMessage.into()).await?; // actor 2 should be recreated

    drop_notifies
        .get(&2)
        .ok_or("Missing notify 2")?
        .notified()
        .await; // wait for actor 2 to drop
    let drop_count_2_after = counters
        .get(&2)
        .ok_or("Missing counters 2")?
        .drop_counter
        .load(Ordering::Relaxed);
    let create_count_2_after = counters
        .get(&2)
        .ok_or("Missing counters 2")?
        .created_counter
        .load(Ordering::Relaxed);

    // assert
    assert_that!(drop_count_1, eq(create_count_1));
    assert_that!(drop_count_2, eq(create_count_2));
    assert_that!(drop_count_2_after, eq(create_count_2_after));
    assert_that!(state_1_before, eq(3));
    assert_that!(state_2_before, eq(3));
    assert_that!(val_1_after, eq(1));
    assert_that!(val_2_after, eq(2));

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}
