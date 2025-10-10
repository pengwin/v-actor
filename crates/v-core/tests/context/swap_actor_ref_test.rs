use googletest::prelude::{assert_that, eq};
use rstest::{fixture, rstest};
use test_log::test;

use v_core::actor::ActorParameters;
use v_core::context::{ActorWithContext, SwapActorRef};
use v_core::executor::ExecutorName;
use v_core::executor::registry::ExecutorRegistry;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::registry::VirtualActorRegistry;
use v_core::runtime::{Runtime, RuntimeConfig};

use v_core::actor::ActorRunnerParameters;
use v_core::registry::RegistryBuilder;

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
fn runtime(executor_registry: ExecutorRegistry, actor_registry: VirtualActorRegistry) -> Runtime {
    Runtime::new(
        tracing::Span::none(),
        RuntimeConfig::default(),
        actor_registry,
        executor_registry,
    )
}

#[rstest]
#[test(tokio::test)]
async fn should_return_none_on_default() {
    // arrange
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();

    // act
    let current = swap_ref.current();

    // assert
    assert!(current.is_none());
}

#[rstest]
#[test(tokio::test)]
async fn should_return_none_for_id_on_default() {
    // arrange
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();

    // act
    let id = swap_ref.id();

    // assert
    assert!(id.is_none());
}

#[rstest]
#[test(tokio::test)]
async fn should_swap_actor_ref(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();

    // act
    let swapped = swap_ref.swap(actor_ref);

    // assert
    assert!(swap_ref.current().is_some());
    assert_that!(swapped.id(), eq(Some(id)));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_current_after_swap(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();

    // act
    let _ = swap_ref.swap(actor_ref);
    let current = swap_ref.current();

    // assert
    let Some(current) = current else {
        panic!("Expected Some(ActorRef), got None");
    };
    assert_that!(current.id(), eq(Some(id)));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_id_after_swap(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();

    // act
    let _ = swap_ref.swap(actor_ref);
    let swapped_id = swap_ref.id();

    // assert
    assert!(swapped_id.is_some());
    assert_that!(swapped_id, eq(Some(id)));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_swap_multiple_times(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let params = ActorParameters::default();

    let ctx1 = TestActor::new_ctx(&1u8, &params, &runtime_ref);
    let actor_ref1 = ctx1.downgrade();

    let ctx2 = TestActor::new_ctx(&2u8, &params, &runtime_ref);
    let actor_ref2 = ctx2.downgrade();

    // act
    let _ = swap_ref.swap(actor_ref1);
    assert!(swap_ref.current().is_some());

    let _ = swap_ref.swap(actor_ref2);

    // assert
    assert!(swap_ref.current().is_some());
    assert_that!(swap_ref.id(), eq(Some(2u8)));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_none_when_actor_context_dropped(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let actor_ref = {
        let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
        let actor_ref = ctx.downgrade();
        let _ = swap_ref.swap(actor_ref.clone());
        actor_ref
    }; // ctx dropped here

    // Wait for finish notification
    actor_ref.wait_for_finish().await;

    // act
    let current = swap_ref.current();

    // assert
    assert!(current.is_none());

    Ok(())
}

#[rstest]
#[test(tokio::test)]
#[allow(clippy::redundant_clone)]
async fn should_clone_swap_actor_ref(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();
    let _ = swap_ref.swap(actor_ref);

    // act
    let cloned_swap_ref = swap_ref.clone();

    // assert
    assert!(cloned_swap_ref.current().is_some());
    assert_that!(cloned_swap_ref.id(), eq(Some(id)));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_share_state_between_clones(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let cloned_swap_ref = swap_ref.clone();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();

    // act
    let _ = swap_ref.swap(actor_ref);

    // assert - cloned ref should see the swapped value
    assert!(cloned_swap_ref.current().is_some());
    assert_that!(cloned_swap_ref.id(), eq(Some(id)));

    // act - swap through cloned ref
    let ctx2 = TestActor::new_ctx(&2u8, &params, &runtime_ref);
    let actor_ref2 = ctx2.downgrade();
    let _ = cloned_swap_ref.swap(actor_ref2);

    // assert - original ref should see the new swapped value
    assert!(swap_ref.current().is_some());
    assert_that!(swap_ref.id(), eq(Some(2u8)));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_none_when_actor_stopped(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();
    let _ = swap_ref.swap(actor_ref);

    // act - stop the actor
    ctx.stop();

    // assert
    assert!(swap_ref.current().is_none());

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn swap_returns_copy_of_swapped_ref(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let swap_ref = SwapActorRef::<TestVirtualActor>::default();
    let id = 42u8;
    let params = ActorParameters::default();
    let ctx = TestActor::new_ctx(&id, &params, &runtime_ref);
    let actor_ref = ctx.downgrade();

    // act
    let returned_ref = swap_ref.swap(actor_ref);

    // assert - swap should return a copy of the swapped ref
    assert_that!(returned_ref.id(), eq(Some(id)));

    Ok(())
}
