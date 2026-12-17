use std::time::Duration;

use googletest::prelude::{assert_that, contains_each, eq};
use rstest::{fixture, rstest};
use test_log::test;

use v_core::{
    actor::ActorParameters,
    context::{ActorContext, ActorLifecycleState, ActorWithContext},
    runtime::Runtime,
    virtual_actor::VirtualActor,
};
use v_runtime::actors::gc::{
    AddActorMessage, GarbageCollectorForActor, GcActor, GcActorEnvelope, GcActorsMessage,
    GcVirtualActor,
};

use crate::test_actors::test_actor::{TestActor, TestVirtualActor};

type Gc = GarbageCollectorForActor<TestVirtualActor>;

/// A tracked test actor with the message that adds it to the collector and the collector context.
struct GcEnv {
    actor_ctx: ActorContext<TestVirtualActor>,
    add_msg: AddActorMessage<TestVirtualActor>,
    gc_ctx: ActorContext<GcVirtualActor<TestVirtualActor>>,
    _runtime: Runtime,
}

#[fixture]
fn env(#[default(false)] start_gc: bool) -> GcEnv {
    let runtime = Runtime::default();
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let gc_ctx = GcActor::<TestVirtualActor>::new_ctx(
        &TestVirtualActor::name(),
        &ActorParameters::default(),
        &runtime_ref,
    );

    GcEnv {
        add_msg: AddActorMessage {
            id: 42,
            actor_ref: actor_ctx.downgrade(),
            start_gc,
        },
        actor_ctx,
        gc_ctx,
        _runtime: runtime,
    }
}

#[fixture]
fn gc(#[default(Duration::from_secs(1))] idle_timeout: Duration) -> Gc {
    Gc::new(idle_timeout, Duration::from_secs(1))
}

#[rstest]
#[test(tokio::test)]
async fn should_add_actor_to_list(
    env: GcEnv,
    mut gc: Gc,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let GcEnv {
        actor_ctx,
        add_msg,
        gc_ctx,
        ..
    } = env;

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // collect stats
    let stats = gc.collect_stats();

    // assert
    let keys = stats.keys().copied().collect::<Vec<_>>();
    assert_that!(keys, contains_each![&42]);

    // cleanup
    drop(actor_ctx);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_not_add_actor_with_dropped_ctx(
    env: GcEnv,
    mut gc: Gc,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let GcEnv {
        actor_ctx,
        add_msg,
        gc_ctx,
        ..
    } = env;
    drop(actor_ctx);

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // collect stats
    let stats = gc.collect_stats();

    // assert
    assert_that!(stats.keys().copied().count(), eq(0));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_collect_actors_with_dropped_ctx(
    env: GcEnv,
    mut gc: Gc,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let GcEnv {
        actor_ctx,
        add_msg,
        gc_ctx,
        ..
    } = env;

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // collect stats
    let stats = gc.collect_stats();
    let keys_before = stats.keys().copied().collect::<Vec<_>>();

    // drop execution context
    drop(actor_ctx);

    gc.gc_actors(&GcActorsMessage { start_gc: false }.into(), &gc_ctx);

    // collect stats again
    let stats = gc.collect_stats();
    let keys_after = stats.keys().copied().collect::<Vec<u8>>();

    // assert
    assert_that!(keys_before, contains_each![&42]);
    let empty_vec: Vec<u8> = vec![];
    assert_that!(keys_after, eq(&empty_vec));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_graceful_shutdown_idle_actors(
    env: GcEnv,
    #[with(Duration::from_millis(1))] mut gc: Gc,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let GcEnv {
        actor_ctx,
        add_msg,
        gc_ctx,
        ..
    } = env;

    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // act

    // gc before timeout
    gc.gc_actors(&GcActorsMessage { start_gc: false }.into(), &gc_ctx);

    // collect stats
    let stats = gc.collect_stats();
    let keys_before = stats.keys().copied().collect::<Vec<_>>();

    // wait for idle timeout
    tokio::time::sleep(Duration::from_millis(1)).await;

    gc.gc_actors(&GcActorsMessage { start_gc: false }.into(), &gc_ctx);

    let lifecycle_state = actor_ctx.lifecycle_state();
    assert_that!(
        &lifecycle_state,
        eq(&ActorLifecycleState::GracefullyStopped)
    );

    // assert
    assert_that!(keys_before, contains_each![&42]);

    // cleanup
    drop(actor_ctx);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_start_gc_on_add(
    #[with(true)] env: GcEnv,
    mut gc: Gc,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let GcEnv {
        actor_ctx,
        add_msg,
        gc_ctx,
        ..
    } = env;

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // assert
    assert_that!(gc.collection_started, eq(true));
    let env = gc_ctx
        .take_mailbox_rx()
        .ok_or("Failed to take mailbox rx")?
        .recv(&gc_ctx)
        .await
        .ok_or("Failed to receive GcActorsMessage")?;

    match env {
        GcActorEnvelope::GcActors((msg, _)) => {
            let start_gc = msg.message.start_gc;
            assert_that!(start_gc, eq(true));
        }
        _ => panic!("Unexpected message type"),
    }

    // cleanup
    drop(actor_ctx);

    Ok(())
}
