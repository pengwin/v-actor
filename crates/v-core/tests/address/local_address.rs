use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_lite::FutureExt;

use googletest::prelude::{assert_that, eq, le};
use rstest::{fixture, rstest};
use test_log::test;

use v_core::actor::Actor;
use v_core::actor::ActorParameters;
use v_core::actor::ActorRunnerError;
use v_core::executor::ActorSpawnError;
use v_core::executor::ExecutorName;
use v_core::executor::registry::ExecutorRegistry;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::registry::ActorActivationError;
use v_core::registry::VirtualActorRegistry;
use v_core::runtime::RuntimeConfig;
use v_core::virtual_actor::ActorAddressError;
use v_core::virtual_actor::ActorAddressInnerError;
use v_core::virtual_actor::MessageSendError;
use v_core::virtual_actor::VirtualActorAddress;

use v_core::actor::ActorRunnerParameters;
use v_core::message::MessageProcessingError;
use v_core::runtime::Runtime;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::{
    CommunicateMessage, ExternalCounterMessage, IncrementMessage, PanicMessage, SignalMessage,
    StopMessage, TestMessage, WaitMessage,
};
use crate::actors::test_actor::{TestActor, TestActorFactory, TestVirtualActor};

#[rstest]
#[test]
fn assert_actor_send_error_size() {
    // Check that the size of the ActorAddressError enum is 128 bytes
    assert_that!(std::mem::size_of::<ActorAddressError>(), le(128));
}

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
fn counter() -> Arc<AtomicU8> {
    Arc::new(AtomicU8::new(0))
}

#[fixture]
fn wait_msg() -> WaitMessage {
    WaitMessage::new(Duration::from_millis(100))
}

#[fixture]
fn signal_msg() -> SignalMessage {
    SignalMessage::new()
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
async fn should_return_name_of_local_actor(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    addr.send_local(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_eq!(addr.name(), Some(<TestActor as Actor>::name()));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_send_message(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

    let res = addr.send_local(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_that!(
        addr.name().as_ref(),
        eq(Some(&<TestActor as Actor>::name()))
    );
    assert_that!(res, eq(10));

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_dispatch_message(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    // act
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

    addr.dispatch_local(IncrementMessage.into()).await?;
    addr.dispatch_local(IncrementMessage.into()).await?;
    let state = addr.send_local(IncrementMessage.into()).await?;

    // assert
    assert_eq!(state, 3);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_panic(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    // send message to activate actor
    let _ = addr.send_local(TestMessage { value: 5 }.into()).await?;

    // act
    let msg = "SomeText";
    let res = addr
        .send_local(
            PanicMessage {
                value: msg.to_string(),
            }
            .into(),
        )
        .await;

    // asserts
    match res {
        Err(ActorAddressError {
            actor: _,
            message: _,
            actor_id: _,
            local_actor: _,
            error:
                ActorAddressInnerError::LocalError(MessageSendError::MessageProcessingError(
                    MessageProcessingError::HandlerPanic(panic_msg),
                )),
        }) => {
            assert_eq!(panic_msg, format!("PanicMessage: {msg}"));
        }
        _ => panic!("Expected result {res:?}"),
    }

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_restart_stopped_actor(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    // send message to activate actor
    let _ = addr.send_local(TestMessage { value: 5 }.into()).await?;

    // send messages to increment the state
    addr.send_local(IncrementMessage.into()).await?;
    addr.send_local(IncrementMessage.into()).await?;
    let old_state = addr.send_local(IncrementMessage.into()).await?;
    assert_eq!(old_state, 3);

    // act
    // stop the actor to reset state
    addr.send_local(StopMessage.into()).await?;
    for _ in 0..10 {
        addr.send_local(IncrementMessage.into()).await?;
    }
    let res = addr.send_local(IncrementMessage.into()).await?;

    // asserts
    assert_eq!(res, 11);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_reactivate_removed_actor(
    actor_registry: VirtualActorRegistry,
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

    // send messages to increment the state
    addr.send_local(IncrementMessage.into()).await?;
    addr.send_local(IncrementMessage.into()).await?;
    let old_state = addr.send_local(IncrementMessage.into()).await?;
    assert_eq!(old_state, 3);

    // act
    // stop the actor to reset state
    addr.send_local(StopMessage.into()).await?;
    actor_registry.remove_if_stopped::<TestVirtualActor>(&42)?;
    let res = addr.send_local(IncrementMessage.into()).await?;

    // asserts
    assert_eq!(res, 1);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_communicate_other_actors(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

    // act
    let res = addr
        .send_local(CommunicateMessage { value: 5 }.into())
        .await??;

    // asserts
    assert_eq!(res, 15);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_process_dispatched_messages_after_graceful_shutdown(
    runtime: Runtime,
    counter: Arc<AtomicU8>,
    #[from(wait_msg)] wait_mgs: WaitMessage,
    // message should be executed at the end
    signal_msg: SignalMessage,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    let addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

    let wait_ct = signal_msg.notify.clone();
    let ct = wait_mgs.notify.clone();

    // act
    addr.dispatch_local(wait_mgs.into()).await?;
    addr.dispatch_local(StopMessage.into()).await?;
    addr.dispatch_local(
        ExternalCounterMessage {
            counter: counter.clone(),
        }
        .into(),
    )
    .await?;
    addr.dispatch_local(
        ExternalCounterMessage {
            counter: counter.clone(),
        }
        .into(),
    )
    .await?;
    addr.dispatch_local(
        ExternalCounterMessage {
            counter: counter.clone(),
        }
        .into(),
    )
    .await?;
    addr.dispatch_local(signal_msg.into()).await?;

    ct.notify_one();

    // asserts
    let timeout_fut = async {
        let duration = Duration::from_millis(200);
        tokio::time::sleep(duration).await;
        panic!("Timeout after {duration:?}");
    };
    wait_ct.notified().or(timeout_fut).await;
    let val = counter.load(Ordering::Relaxed);
    assert_eq!(val, 3);

    Ok(())
}

/// The factory error is known as soon as the actor task ends; the caller must not sit out
/// the start timeout (one second by default) before it gets the error.
#[rstest]
#[test(tokio::test)]
async fn should_return_factory_error_without_waiting_for_the_start_timeout(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&TestVirtualActor::ID_WITH_ERROR)?;

    // act
    let res = tokio::time::timeout(
        Duration::from_millis(250),
        addr.send_local(IncrementMessage.into()),
    )
    .await;

    // assert
    assert!(
        matches!(
            res,
            Ok(Err(ActorAddressError {
                error: ActorAddressInnerError::ActorActivationError(
                    ActorActivationError::ActorSpawnError(ActorSpawnError::ActorFinishedWithError(
                        ActorRunnerError::ActorFactoryError(_)
                    ))
                ),
                ..
            }))
        ),
        "expected a prompt factory error, got {res:?}"
    );

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_return_factory_error(runtime: Runtime) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();

    let id = TestVirtualActor::ID_WITH_ERROR;
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&id)?;

    // send messages to get factory error
    let msg = IncrementMessage;
    let res = addr.send_local(msg.into()).await;

    // asserts
    assert!(res.is_err());
    match res {
        Err(ActorAddressError {
            actor: _,
            message: _,
            actor_id: _,
            local_actor: _,
            error:
                ActorAddressInnerError::ActorActivationError(ActorActivationError::ActorSpawnError(
                    ActorSpawnError::ActorFinishedWithError(err),
                )),
        }) => match err {
            ActorRunnerError::ActorFactoryError(factory_err) => {
                assert_eq!(
                    factory_err.error,
                    "TestFactoryError: Cannot create TestActor with id 255"
                );
            }
            _ => panic!("Expected ActorFactoryError, got {err:?}"),
        },
        _ => panic!("Expected result {res:?}"),
    }

    Ok(())
}

#[derive(Clone)]
struct SlowStartActorFactory;

impl v_core::actor::ActorFactory for SlowStartActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: v_core::actor::ActorId<Self::Actor>,
        _: &v_core::runtime::RuntimeRef,
    ) -> Result<Self::Actor, v_core::actor::ActorFactoryError> {
        tokio::time::sleep(Duration::from_millis(250)).await;
        Ok(TestActor::new(id))
    }
}

/// A runtime whose actor factory takes longer than the start timeout.
#[fixture]
fn slow_start_runtime(executor_name: ExecutorName, executor_registry: ExecutorRegistry) -> Runtime {
    let params = ActorRunnerParameters::<SlowStartActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            lifetime: v_core::actor::Lifetime::Pinned,
            ..Default::default()
        },
        SlowStartActorFactory,
    );
    let actor_registry = RegistryBuilder::default()
        .register_with_parameters(executor_name, params, None)
        .build();
    let config = RuntimeConfig {
        actor_shutdown_timeout: Duration::from_millis(30),
        task_start_timeout: Duration::from_millis(30),
    };
    Runtime::new(
        tracing::Span::none(),
        config,
        actor_registry,
        executor_registry,
    )
}

#[rstest]
#[test(tokio::test)]
async fn should_return_start_timeout_when_factory_hangs(
    #[from(slow_start_runtime)] runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime_ref = runtime.weak();
    let addr = runtime_ref.local_addr::<TestVirtualActor>(&7)?;
    let res = addr.send_local(IncrementMessage.into()).await;

    assert!(
        matches!(
            res,
            Err(ActorAddressError {
                error: ActorAddressInnerError::ActorActivationError(
                    ActorActivationError::ActorSpawnError(ActorSpawnError::ActorStartTimeout)
                ),
                ..
            })
        ),
        "Expected ActorStartTimeout, got {res:?}"
    );

    runtime.shutdown(Duration::from_millis(500)).await?;
    Ok(())
}
