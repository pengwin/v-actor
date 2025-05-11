use std::time::Duration;

use googletest::prelude::{assert_that, contains_each, eq};
use test_log::test;

use v_core::{
    actor::{Actor, ActorId, ActorParameters},
    context::{ActorContext, RuntimeContext, WeakContext},
    executor::registry::ExecutorRegistryBuilder,
    mailbox::new_mailbox,
    registry::RegistryBuilder,
    virtual_actor::VirtualActor,
};
use v_runtime::actors::gc::{
    AddActorMessage, GarbageCollectorForActor, GcActor, GcActorEnvelope, GcActorsMessage,
    GcVirtualActor,
};
use v_tokio_runtime::TokioRuntime;

use crate::test_actors::test_actor::{TestActor, TestVirtualActor};

#[test(tokio::test)]
async fn should_add_actor_to_list() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let ctx = RuntimeContext::new(tracing::info_span!("test_span"), &actor_reg, &executor_reg);

    let actor_ctx = ctx.new_ctx(&ActorParameters::default());

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx: actor_ctx.downgrade(),
        actor_registry: actor_reg.clone(),
        start_gc: false,
    };

    let gc_ctx = create_gc_ctx::<TestVirtualActor>(&ctx);
    let mut gc = GarbageCollectorForActor::<TokioRuntime, TestVirtualActor>::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        &actor_reg,
    );

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // collect stats
    let stats = gc.collect_stats();

    // assert
    let keys = stats.keys().copied().collect::<Vec<_>>();
    assert_that!(keys, contains_each![&42]);

    // cleanup
    drop(ctx);
    drop(actor_ctx);

    Ok(())
}

#[test(tokio::test)]
async fn should_not_add_actor_with_dropped_ctx() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let ctx = RuntimeContext::new(tracing::info_span!("test_span"), &actor_reg, &executor_reg);

    let actor_ctx = ctx.new_ctx(&ActorParameters::default());
    let weak_ctx = actor_ctx.downgrade();
    drop(actor_ctx);

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx,
        actor_registry: actor_reg.clone(),
        start_gc: false,
    };

    let gc_ctx = create_gc_ctx::<TestVirtualActor>(&ctx);
    let mut gc = GarbageCollectorForActor::<TokioRuntime, TestVirtualActor>::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        &actor_reg,
    );

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // collect stats
    let stats = gc.collect_stats();

    // assert
    assert_that!(stats.keys().copied().count(), eq(0));

    // cleanup
    drop(ctx);

    Ok(())
}

#[test(tokio::test)]
async fn should_collect_actors_with_dropped_ctx() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let ctx = RuntimeContext::new(tracing::info_span!("test_span"), &actor_reg, &executor_reg);

    let actor_ctx = ctx.new_ctx(&ActorParameters::default());

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx: actor_ctx.downgrade(),
        actor_registry: actor_reg.clone(),
        start_gc: false,
    };

    let gc_ctx = create_gc_ctx::<TestVirtualActor>(&ctx);
    let mut gc = GarbageCollectorForActor::<TokioRuntime, TestVirtualActor>::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        &actor_reg,
    );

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
    let keys_after = stats.keys().copied().collect::<Vec<_>>();

    // assert
    assert_that!(keys_before, contains_each![&42]);
    assert_that!(keys_after, eq(&vec![]));

    // cleanup
    drop(ctx);

    Ok(())
}

#[test(tokio::test)]
async fn should_graceful_shutdown_idle_actors() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();

    let runtime_ctx =
        RuntimeContext::new(tracing::info_span!("test_span"), &actor_reg, &executor_reg);
    let (weak_ctx, actor_ctx) = create_actor_ctx::<TestActor>(&42, &runtime_ctx);

    let actor_context = weak_ctx.upgrade().ok_or("Failed to upgrade weak context")?;

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx,
        actor_registry: actor_reg.clone(),
        start_gc: false,
    };

    let idle_timeout = Duration::from_millis(1);
    let gc_ctx = create_gc_ctx::<TestVirtualActor>(&runtime_ctx);
    let mut gc = GarbageCollectorForActor::<TokioRuntime, TestVirtualActor>::new(
        idle_timeout,
        Duration::from_secs(1),
        &actor_reg,
    );

    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // act

    // gc before timeout
    gc.gc_actors(&GcActorsMessage { start_gc: false }.into(), &gc_ctx);

    // collect stats
    let stats = gc.collect_stats();
    let keys_before = stats.keys().copied().collect::<Vec<_>>();

    // wait for idle timeout
    tokio::time::sleep(idle_timeout).await;

    gc.gc_actors(&GcActorsMessage { start_gc: false }.into(), &gc_ctx);

    assert_that!(actor_context.is_graceful_canceled(), eq(true));

    // assert
    assert_that!(keys_before, contains_each![&42]);

    // cleanup
    drop(runtime_ctx);
    drop(actor_ctx);
    drop(actor_context);

    Ok(())
}

#[test(tokio::test)]
async fn should_start_gc_on_add() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx =
        RuntimeContext::new(tracing::info_span!("test_span"), &actor_reg, &executor_reg);

    let actor_ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx: actor_ctx.downgrade(),
        actor_registry: actor_reg.clone(),
        start_gc: true,
    };

    let gc_ctx = runtime_ctx.new_ctx(&ActorParameters::default());
    let (tx, mut rx) = new_mailbox::<TokioRuntime, GcVirtualActor<TestVirtualActor>>(10);
    let gc_ctx = ActorContext::<TokioRuntime, GcVirtualActor<TestVirtualActor>>::new(
        &TestVirtualActor::name(),
        gc_ctx,
        &tx,
    );

    let mut gc = GarbageCollectorForActor::<TokioRuntime, TestVirtualActor>::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        &actor_reg,
    );

    // act
    gc.add_actor(add_msg.into(), &gc_ctx).await;

    // assert
    assert_that!(gc.collection_started, eq(true));
    let env = rx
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
    drop(runtime_ctx);
    drop(actor_ctx);

    Ok(())
}

fn create_gc_ctx<A: VirtualActor>(
    runtime_ctx: &RuntimeContext<TokioRuntime>,
) -> ActorContext<TokioRuntime, GcVirtualActor<A>> {
    let (_, ctx) = create_actor_ctx::<GcActor<TokioRuntime, A>>(&A::name(), runtime_ctx);
    ctx
}

fn create_actor_ctx<A: Actor<TokioRuntime>>(
    id: &ActorId<TokioRuntime, A>,
    runtime_ctx: &RuntimeContext<TokioRuntime>,
) -> (
    WeakContext<TokioRuntime>,
    ActorContext<TokioRuntime, A::VirtualActor>,
) {
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());
    let (tx, _) = new_mailbox::<TokioRuntime, A::VirtualActor>(10);
    let weak = ctx.downgrade();
    (
        weak,
        ActorContext::<TokioRuntime, A::VirtualActor>::new(id, ctx, &tx),
    )
}
