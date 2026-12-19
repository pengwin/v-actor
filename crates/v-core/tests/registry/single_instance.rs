use std::{sync::Arc, time::Duration};

use futures_lite::FutureExt;
use rstest::{fixture, rstest};
use test_log::test;

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    executor::{
        ActorSpawnError, registry::ExecutorRegistryBuilder,
        single_threaded::SingleThreadedExecutorParams,
    },
    registry::{ActorActivationError, RegistryBuilder},
    runtime::{Runtime, RuntimeConfig},
    virtual_actor::{ActorAddressError, ActorAddressInnerError},
};

use crate::actors::probe_actor::{
    InstanceNumberMessage, Probe, ProbeActorFactory, ProbeVirtualActor, StopAndHoldMessage,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A runtime with the probe actor registered, and the probe that counts its instances.
struct Scene {
    runtime: Runtime,
    probe: Arc<Probe>,
}

#[fixture]
fn timeout() -> Duration {
    Duration::from_secs(5)
}

/// `timeout` is both the start timeout and the time a request waits for a stopping instance.
#[fixture]
fn scene(#[default(false)] slow_factory: bool, timeout: Duration) -> Scene {
    let probe = Arc::new(Probe::default());
    let params = ActorRunnerParameters::<ProbeActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            lifetime: v_core::actor::Lifetime::Pinned,
            ..Default::default()
        },
        ProbeActorFactory {
            probe: Arc::clone(&probe),
            slow: slow_factory,
        },
    );
    let runtime = Runtime::new(
        tracing::Span::none(),
        RuntimeConfig {
            task_start_timeout: timeout,
            actor_shutdown_timeout: timeout,
        },
        RegistryBuilder::default()
            .register_with_parameters("test_executor", params, None)
            .build(),
        ExecutorRegistryBuilder::default()
            .register(SingleThreadedExecutorParams {
                name: "test_executor".into(),
                stack_size: None,
                start_queue_limit: 10,
            })
            .build(),
    );
    Scene { runtime, probe }
}

/// How long a test waits to see that something does not happen.
#[fixture]
fn quiet() -> Duration {
    Duration::from_millis(100)
}

#[rstest]
#[test(tokio::test)]
async fn stopped_actor_is_not_replaced_before_it_finishes(
    scene: Scene,
    quiet: Duration,
) -> TestResult {
    // arrange: instance 1 is stopped, and its handler is still running
    let runtime_ref = scene.runtime.weak();
    let addr = runtime_ref.local_addr::<ProbeVirtualActor>(&1)?;
    addr.dispatch_local(StopAndHoldMessage.into()).await?;
    scene.probe.holding.notified().await;

    // act: a new request arrives while the stopped instance still exists
    let request = addr.send_local(InstanceNumberMessage.into());
    tokio::pin!(request);
    let early = async { Some((&mut request).await) }
        .or(async {
            tokio::time::sleep(quiet).await;
            None
        })
        .await;

    // assert: the request waits, and no second instance was created
    assert!(early.is_none(), "answered while the old instance exists");
    assert_eq!(scene.probe.constructed(), 1);
    assert_eq!(scene.probe.live(), 1);

    // act: the old instance finishes
    scene.probe.hold_gate.notify_one();
    let number = request.await?;

    // assert: only now the next instance exists, and the two never overlapped
    assert_eq!(number, 2);
    assert_eq!(scene.probe.max_live(), 1);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn request_fails_when_the_stopped_actor_does_not_finish(
    #[with(false, Duration::from_millis(50))] scene: Scene,
) -> TestResult {
    // arrange: instance 1 is stopped and never leaves its handler
    let runtime_ref = scene.runtime.weak();
    let addr = runtime_ref.local_addr::<ProbeVirtualActor>(&1)?;
    addr.dispatch_local(StopAndHoldMessage.into()).await?;
    scene.probe.holding.notified().await;

    // act
    let res = addr.send_local(InstanceNumberMessage.into()).await;

    // assert: an error, not a second instance
    assert!(
        matches!(
            res,
            Err(ActorAddressError {
                error: ActorAddressInnerError::ActorActivationError(
                    ActorActivationError::PreviousInstanceStillStopping(_)
                ),
                ..
            })
        ),
        "expected PreviousInstanceStillStopping, got {res:?}"
    );
    assert_eq!(scene.probe.constructed(), 1);

    scene.probe.hold_gate.notify_one();
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn cancelled_activation_keeps_its_instance(#[with(true)] scene: Scene) -> TestResult {
    // arrange: the first request is cancelled while the factory is creating the actor
    let runtime_ref = scene.runtime.weak();
    let addr = runtime_ref.local_addr::<ProbeVirtualActor>(&1)?;
    {
        let request = addr.send_local(InstanceNumberMessage.into());
        tokio::pin!(request);
        let answered = async {
            let _ = (&mut request).await;
            true
        }
        .or(async {
            scene.probe.creating.notified().await;
            false
        })
        .await;
        assert!(!answered, "answered before the factory finished");
    }

    // act: the factory finishes, and the next request arrives
    scene.probe.create_gate.notify_one();
    let number = addr.send_local(InstanceNumberMessage.into()).await?;

    // assert: it is served by the instance of the cancelled activation
    assert_eq!(number, 1);
    assert_eq!(scene.probe.factory_calls(), 1);
    assert_eq!(scene.probe.max_live(), 1);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn timed_out_activation_leaves_no_instance_behind(
    #[with(true, Duration::from_millis(50))] scene: Scene,
) -> TestResult {
    // arrange
    let runtime_ref = scene.runtime.weak();
    let addr = runtime_ref.local_addr::<ProbeVirtualActor>(&1)?;

    // act: the factory hangs for longer than the start timeout
    let res = addr.send_local(InstanceNumberMessage.into()).await;

    // assert: the start timed out, and the actor of that activation never appears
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
        "expected ActorStartTimeout, got {res:?}"
    );

    scene.probe.creating.notified().await;

    // act: the next request reaches the factory, which works again
    let request = addr.send_local(InstanceNumberMessage.into());
    tokio::pin!(request);
    let number = async { Some((&mut request).await) }
        .or(async {
            scene.probe.creating.notified().await;
            scene.probe.create_gate.notify_one();
            None
        })
        .await;
    let number = match number {
        Some(answer) => answer?,
        None => request.await?,
    };

    // assert: one instance, created by the second activation
    assert_eq!(number, 1);
    assert_eq!(scene.probe.factory_calls(), 2);
    assert_eq!(scene.probe.max_live(), 1);
    Ok(())
}
