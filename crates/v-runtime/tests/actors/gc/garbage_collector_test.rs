use std::collections::HashMap;

use googletest::prelude::{assert_that, contains_each, eq};

use v_core::{
    actor::ActorParameters,
    context::{ActorContext, RuntimeContext},
    executor::registry::ExecutorRegistryBuilder,
    mailbox::new_mailbox,
    registry::RegistryBuilder,
    utils::Promise,
    virtual_actor::VirtualActor,
};
use v_runtime::actors::gc::{
    ActorStatsView, AddActorMessage, GarbageCollector, GcActorsMessage, GcVirtualActor,
    GetStatsMessage,
};
use v_tokio_runtime::TokioRuntime;

use crate::test_actors::test_actor::TestVirtualActor;

#[tokio::test]
async fn should_add_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let ctx = RuntimeContext::new(&actor_reg, &executor_reg);

    let gc_actor_ctx = ctx.new_ctx(&ActorParameters::default());
    let (gc_actor_tx, _) = new_mailbox::<TokioRuntime, GcVirtualActor>(10);
    let gc_actor_ctx = ActorContext::<TokioRuntime, GcVirtualActor>::new(
        &TestVirtualActor::name().to_string(),
        gc_actor_ctx,
        &gc_actor_tx,
    );

    let actor_ctx = ctx.new_ctx(&ActorParameters::default());

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx: actor_ctx.downgrade(),
        actor_registry: actor_reg,
        start_gc: false,
    };

    let boxed_add_msg = add_msg.box_any(None);
    let mut gc = boxed_add_msg.create_collector();

    // act
    gc.add_actor(TestVirtualActor::name(), boxed_add_msg, &gc_actor_ctx)
        .await?;

    // collect stats
    let stats = gc_stats(gc.as_ref()).await?;

    // assert
    let keys = stats.keys().copied().collect::<Vec<_>>();
    assert_that!(keys, contains_each![&42]);

    // cleanup
    drop(ctx);
    drop(actor_ctx);

    Ok(())
}

#[tokio::test]
async fn should_collect_actors_with_dropped_ctx() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_reg = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_reg = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let ctx = RuntimeContext::new(&actor_reg, &executor_reg);

    let gc_actor_ctx = ctx.new_ctx(&ActorParameters::default());
    let (gc_actor_tx, _) = new_mailbox::<TokioRuntime, GcVirtualActor>(10);
    let gc_actor_ctx = ActorContext::<TokioRuntime, GcVirtualActor>::new(
        &TestVirtualActor::name().to_string(),
        gc_actor_ctx,
        &gc_actor_tx,
    );

    let actor_ctx = ctx.new_ctx(&ActorParameters::default());

    let add_msg = AddActorMessage::<TokioRuntime, TestVirtualActor> {
        id: 42,
        weak_ctx: actor_ctx.downgrade(),
        actor_registry: actor_reg,
        start_gc: false,
    };

    let boxed_add_msg = add_msg.box_any(None);
    let mut gc = boxed_add_msg.create_collector();

    // act
    gc.add_actor(TestVirtualActor::name(), boxed_add_msg, &gc_actor_ctx)
        .await?;

    // collect stats
    let stats = gc_stats(gc.as_ref()).await?;
    let keys_before = stats.keys().copied().collect::<Vec<_>>();

    // drop execution context
    drop(actor_ctx);

    gc.gc_actors(GcActorsMessage { start_gc: false }, None, &gc_actor_ctx)
        .await?;

    // collect stats again
    let stats = gc_stats(gc.as_ref()).await?;
    let keys_after = stats.keys().copied().collect::<Vec<_>>();

    // assert
    assert_that!(keys_before, contains_each![&42]);
    assert_that!(keys_after, eq(&vec![]));

    // cleanup
    drop(ctx);

    Ok(())
}

#[allow(clippy::future_not_send)]
async fn gc_stats(
    gc: &dyn GarbageCollector<TokioRuntime>,
) -> Result<HashMap<u8, ActorStatsView>, Box<dyn std::error::Error>> {
    let stats_msg = GetStatsMessage::<TokioRuntime, TestVirtualActor>::default();
    let (tx, rx) = Promise::new();
    let stats_msg = stats_msg.box_any(Some(tx.into()));
    gc.collect_stats(stats_msg)?;
    let stats = rx.wait().await??;

    Ok(stats)
}
