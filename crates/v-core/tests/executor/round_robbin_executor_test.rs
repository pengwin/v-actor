use std::time::Duration;

use rstest::{fixture, rstest};
use test_log::test;

use googletest::prelude::{assert_that, container_eq};

use v_core::actor::{ActorParameters, ActorRunnerParameters};
use v_core::context::{MessageContext, RequestContext};
use v_core::executor::registry::ExecutorRegistry;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::round_robbin::{RoundRobbinExecutor, RoundRobbinExecutorParams};
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::executor::{Executor, ExecutorName};
use v_core::registry::RegistryBuilder;
use v_core::registry::VirtualActorRegistry;
use v_core::runtime::RuntimeConfig;
use v_core::runtime::{Runtime, RuntimeShutdownResult};

use crate::actors::test_actor::{GetThreadNameMessage, TestActorFactory, TestVirtualActor};

#[fixture]
fn message() -> MessageContext<GetThreadNameMessage> {
    GetThreadNameMessage.into()
}

#[fixture]
fn executor_name() -> ExecutorName {
    "test_executor".into()
}

#[fixture]
fn st_params(executor_name: ExecutorName) -> SingleThreadedExecutorParams {
    SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    }
}

#[fixture]
fn round_robbin_params(
    executor_name: ExecutorName,
    st_params: SingleThreadedExecutorParams,
) -> RoundRobbinExecutorParams {
    RoundRobbinExecutorParams {
        name: executor_name,
        count: 4,
        params: st_params,
    }
}

#[fixture]
fn executor_registry(
    executor_name: ExecutorName,
    st_params: SingleThreadedExecutorParams,
) -> ExecutorRegistry {
    let params = RoundRobbinExecutorParams {
        name: executor_name,
        count: 4,
        params: st_params,
    };
    ExecutorRegistryBuilder::default().register(params).build()
}

#[fixture]
fn actor_registry(executor_name: ExecutorName) -> VirtualActorRegistry {
    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            lifetime: v_core::actor::Lifetime::Pinned,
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

#[fixture]
fn default_runtime() -> Runtime {
    Runtime::default()
}

/// A runtime without registered actors and executors.
#[fixture]
fn empty_runtime() -> Runtime {
    Runtime::new(
        tracing::Span::none(),
        RuntimeConfig::default(),
        RegistryBuilder::default().build(),
        ExecutorRegistryBuilder::default().build(),
    )
}

#[fixture]
fn executor(round_robbin_params: RoundRobbinExecutorParams) -> RoundRobbinExecutor {
    RoundRobbinExecutor::new(&round_robbin_params)
}

#[rstest]
#[test(tokio::test)]
async fn should_spawn_actor_on_different_threads(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let mut thread_names = Vec::new();
    for i in 0..10 {
        let addr = runtime_ref.local_addr::<TestVirtualActor>(&i)?;
        let message = GetThreadNameMessage.into();
        let thread_name = addr.send_local(message).await?;
        thread_names.push(thread_name);
    }

    // assert
    let expected_thread_names = vec![
        "test_executor",
        "test_executor-1",
        "test_executor-2",
        "test_executor-3",
        "test_executor",
        "test_executor-1",
        "test_executor-2",
        "test_executor-3",
        "test_executor",
        "test_executor-1",
    ];
    assert_that!(&thread_names, container_eq(expected_thread_names));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_round_robbin_executor_drop_handle(
    #[from(default_runtime)] runtime: Runtime,
    executor: RoundRobbinExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let (executor_handle, mut join_handle) = executor
        .start(&RequestContext::default(), &runtime_ref)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    drop(executor_handle); // drop handle to stop thread

    // assert
    join_handle
        .join()
        .ok_or("Failed to join executor thread")??;

    assert!(join_handle.is_finished());

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_robbin_executor_executor_cancel_token(
    #[from(empty_runtime)] runtime: Runtime,
    executor: RoundRobbinExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let (executor_handle, join_handle) = executor
        .start(&RequestContext::default(), &runtime_ref)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    runtime.shutdown(Duration::from_millis(100)).await?;

    // assert
    let is_finished = join_handle
        .wait_for_finish(Duration::from_micros(10), Duration::from_millis(100))
        .await;
    assert!(
        is_finished,
        "Executor did not finish after cancel token was cancelled"
    );

    // cleanup
    drop(executor_handle);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
#[allow(clippy::never_loop)]
async fn should_shutdown_actors(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // start some actors
    for i in 0..10 {
        let addr = runtime_ref.local_addr::<TestVirtualActor>(&i)?;
        let _ = addr.send_local(GetThreadNameMessage.into()).await?;
    }

    // act
    let res = runtime.shutdown(Duration::from_secs(3)).await;

    // assert
    match res {
        Ok(()) => {}
        Err(err) => {
            for e in err.results {
                match e {
                    RuntimeShutdownResult::ActorsGracefulStopFailed(e) => {
                        panic!("Failed to gracefully stop actors {e:?}");
                    }
                    RuntimeShutdownResult::ExecutorsGracefulStopFailed(e) => {
                        panic!("Failed to gracefully stop executors {e:?}");
                    }
                    RuntimeShutdownResult::WaitActorsShutdownFailed(e) => {
                        panic!("Failed to wait actors shutdown {e:?}");
                    }
                    RuntimeShutdownResult::WaitExecutorsShutdownFailed(e) => {
                        panic!("Failed to wait executors shutdown {e:?}");
                    }
                }
            }
        }
    }

    Ok(())
}
