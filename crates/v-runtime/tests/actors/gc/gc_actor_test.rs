use std::{sync::atomic::Ordering, time::Duration};

use googletest::prelude::{assert_that, contains_each, eq};
use rstest::{fixture, rstest};
use test_log::test;

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters, DefaultActorFactory},
    context::RequestContext,
    registry::ActorActivationError,
};
use v_runtime::{VRuntimeBuilder, actors::gc::GcAddrProvider};

use crate::test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{IncrementMessage, TestActorFactory, TestMessage, TestVirtualActor},
};

/// Upper bound for the graceful shutdown that ends a test. Shutdown returns as soon as the
/// actors have stopped, so the bound only decides when a stuck shutdown is reported; a tight
/// one fails whenever the machine is busy.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

#[fixture]
fn runtime_builder() -> VRuntimeBuilder {
    VRuntimeBuilder::default()
}

#[fixture]
fn request_ctx() -> RequestContext {
    RequestContext::default()
}

#[fixture]
fn gc_period() -> Duration {
    Duration::from_millis(1)
}

/// Actors which stay alive long enough for the collector to record their statistics.
#[fixture]
fn stats_parameters(gc_period: Duration) -> ActorRunnerParameters<TestActorFactory> {
    ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters::default().collected(Duration::from_millis(100), gc_period),
        TestActorFactory::default(),
    )
}

/// Actors which become idle after a millisecond, with the factory that counts their drops.
struct IdleActors {
    factory: TestActorFactory,
    parameters: ActorRunnerParameters<TestActorFactory>,
}

#[fixture]
fn idle_actors() -> IdleActors {
    let factory = TestActorFactory::default();
    let idle_timeout = Duration::from_millis(1);
    let parameters = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters::default().collected(idle_timeout, idle_timeout / 100),
        factory.clone(),
    );
    IdleActors {
        factory,
        parameters,
    }
}

#[rstest]
#[test(tokio::test)]
async fn should_register_gc_actor(
    runtime_builder: VRuntimeBuilder,
    request_ctx: RequestContext,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory::default())
        })
        .build("test_node");
    let runtime_ref = runtime.weak();

    // assert
    let addr = runtime_ref.gc_addr::<TestVirtualActor>()?;
    let res = addr.get_stats(&request_ctx).await?;
    assert!(res.is_empty());

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_not_register_gc_actor_for_a_pinned_type(
    runtime_builder: VRuntimeBuilder,
) -> Result<(), Box<dyn std::error::Error>> {
    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(ActorRunnerParameters::<TestActorFactory>::new(
                ActorParameters::default().pinned(),
                TestActorFactory::default(),
            ))
        })
        .build("test_node");
    let runtime_ref = runtime.weak();

    // assert
    let res = runtime_ref.gc_addr::<TestVirtualActor>();
    match res {
        Err(ActorActivationError::ActorNotFound(_)) => {}
        _ => panic!("Expected ActorNotActivated error"),
    }

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

/// The same actors as `idle_actors`, pinned: an instance outlives the idle timeout many
/// times over and keeps its state.
#[rstest]
#[test(tokio::test)]
async fn should_keep_pinned_actors_alive_past_the_idle_timeout(
    runtime_builder: VRuntimeBuilder,
    #[from(idle_actors)] pinned: IdleActors,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let IdleActors {
        factory,
        mut parameters,
    } = pinned;
    parameters.parameters = parameters.parameters.pinned();
    let counters = factory.counters;
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| builder.register(parameters))
        .build("test_node");
    let runtime_ref = runtime.weak();
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&1)?;

    // act
    addr.send_local(IncrementMessage.into()).await?;
    addr.send_local(IncrementMessage.into()).await?;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let state = addr.send_local(IncrementMessage.into()).await?;
    let counter = counters.get_sync(&1).ok_or("Missing counters 1")?;
    let (created, dropped) = (
        counter.created_counter.load(Ordering::Relaxed),
        counter.drop_counter.load(Ordering::Relaxed),
    );

    // assert
    assert_that!(state, eq(3));
    assert_that!(created, eq(1));
    assert_that!(dropped, eq(0));

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_add_actor_to_gc(
    runtime_builder: VRuntimeBuilder,
    request_ctx: RequestContext,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory::default())
        })
        .build("test_node");
    let runtime_ref = runtime.weak();

    let tets_addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    tets_addr
        .send_local(TestMessage { value: 10 }.into())
        .await?;

    // act
    let addr = runtime_ref.gc_addr::<TestVirtualActor>()?;
    let res = addr.get_stats(&request_ctx).await?;
    let keys = res.keys().copied().collect::<Vec<_>>();

    // assert
    assert_that!(keys, contains_each![&42]);

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_update_actor_stats(
    runtime_builder: VRuntimeBuilder,
    request_ctx: RequestContext,
    gc_period: Duration,
    #[from(stats_parameters)] parameters: ActorRunnerParameters<TestActorFactory>,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| builder.register(parameters))
        .build("test_node");
    let runtime_ref = runtime.weak();

    let addr = runtime_ref.gc_addr::<TestVirtualActor>()?;

    let test_addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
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
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_update_actor_stats_multiple_actor_types(
    runtime_builder: VRuntimeBuilder,
    request_ctx: RequestContext,
    gc_period: Duration,
    #[from(stats_parameters)] parameters: ActorRunnerParameters<TestActorFactory>,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder
                .register(parameters)
                .register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build("test_node");
    let runtime_ref = runtime.weak();

    let gc_test = runtime_ref.gc_addr::<TestVirtualActor>()?;
    let gc_default = runtime_ref.gc_addr::<DefaultVirtualActor>()?;

    let test_addr_1 = runtime_ref.local_addr::<TestVirtualActor>(&1)?;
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
    let test_addr_2 = runtime_ref.local_addr::<TestVirtualActor>(&2)?;
    test_addr_2
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_2
        .send_local(TestMessage { value: 10 }.into())
        .await?;
    test_addr_2
        .send_local(TestMessage { value: 10 }.into())
        .await?;

    let def_addr = runtime_ref.local_addr::<DefaultVirtualActor>(&())?;
    def_addr.send_local(().into()).await?;
    def_addr.send_local(().into()).await?;
    tokio::time::sleep(gc_period * 2).await;
    let res_test = gc_test.get_stats(&request_ctx).await?;
    let res_default = gc_default.get_stats(&request_ctx).await?;

    // act

    // assert
    assert_eq!(res_test.len(), 2, "TestActor count");
    assert_eq!(res_default.len(), 1, "DefaultActor count");

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_stop_idle_actors(
    runtime_builder: VRuntimeBuilder,
    idle_actors: IdleActors,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let IdleActors {
        factory,
        parameters,
    } = idle_actors;
    let counters = factory.counters;
    let drop_notifies = factory.drop_notifies;

    let runtime = runtime_builder
        .with_executor("test_executor", |builder| builder.register(parameters))
        .build("test_node");
    let runtime_ref = runtime.weak();

    let test_addr_1 = runtime_ref.local_addr::<TestVirtualActor>(&1)?;
    let test_addr_2 = runtime_ref.local_addr::<TestVirtualActor>(&2)?;

    // act
    test_addr_1.send_local(IncrementMessage.into()).await?;
    test_addr_1.send_local(IncrementMessage.into()).await?;
    let state_1_before = test_addr_1.send_local(IncrementMessage.into()).await?; // prepare state for actor 1

    test_addr_2.send_local(IncrementMessage.into()).await?;
    test_addr_2.send_local(IncrementMessage.into()).await?;
    let state_2_before = test_addr_2.send_local(IncrementMessage.into()).await?; // prepare state for actor 2

    drop_notifies
        .get_sync(&1)
        .ok_or("Missing notify 1")?
        .notified()
        .await; // wait for actor 1 to drop
    drop_notifies
        .get_sync(&2)
        .ok_or("Missing notify 2")?
        .notified()
        .await; // wait for actor 2 to drop
    let drop_count_1 = counters
        .get_sync(&1)
        .ok_or("Missing counters 1")?
        .drop_counter
        .load(Ordering::Relaxed);
    let create_count_1 = counters
        .get_sync(&1)
        .ok_or("Missing counters 1")?
        .created_counter
        .load(Ordering::Relaxed);
    let drop_count_2 = counters
        .get_sync(&2)
        .ok_or("Missing drop counter 2")?
        .drop_counter
        .load(Ordering::Relaxed);
    let create_count_2 = counters
        .get_sync(&2)
        .ok_or("Missing counters 1")?
        .created_counter
        .load(Ordering::Relaxed);

    let val_1_after = test_addr_1.send_local(IncrementMessage.into()).await?; // actor 1 should be recreated
    test_addr_2.send_local(IncrementMessage.into()).await?;
    let val_2_after = test_addr_2.send_local(IncrementMessage.into()).await?; // actor 2 should be recreated

    drop_notifies
        .get_sync(&2)
        .ok_or("Missing notify 2")?
        .notified()
        .await; // wait for actor 2 to drop
    let drop_count_2_after = counters
        .get_sync(&2)
        .ok_or("Missing counters 2")?
        .drop_counter
        .load(Ordering::Relaxed);
    let create_count_2_after = counters
        .get_sync(&2)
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
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}
