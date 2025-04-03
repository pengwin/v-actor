use std::time::Duration;

use v_async_runtime::{AsyncRuntime, LocalSetExecutor, ThreadExecutor};

use crate::{actor_runner::new_actor_spawner_bundle, utils::Promise, virtual_actor::ActorHandle};

use super::{
    Executor, ExecutorError, ExecutorHandle, ExecutorJoinHandle, types::SpawnerMailboxPromise,
};

/// A single-threaded executor for running virtual actors.
pub struct SingleThreadedExecutor<R: AsyncRuntime> {
    executor_name: String,
    thread_executor: Option<R::ThreadExecutor>,
    start_queue_limit: usize,
}

impl<R: AsyncRuntime> SingleThreadedExecutor<R> {
    /// Creates a new single-threaded executor.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the executor's thread
    /// * `stack_size` - The stack size of the executor's thread
    /// * `start_queue_limit` - The limit of the actors to start in the queue
    #[must_use]
    pub fn new(name: &str, stack_size: Option<usize>, start_queue_limit: usize) -> Self {
        Self {
            executor_name: name.to_string(),
            thread_executor: Some(R::new_thread_executor(name, stack_size)),
            start_queue_limit,
        }
    }
}

impl<R: AsyncRuntime> Executor<R> for SingleThreadedExecutor<R> {
    async fn start(&mut self) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        let thread_executor = self
            .thread_executor
            .take()
            .ok_or(ExecutorError::AlreadyStarted("thread executor is empty"))?;

        // promise of promise, because we need to wait for thread to start and then actor task to start
        let (promise_resolver, promise) = Promise::<R, SpawnerMailboxPromise<R>>::new();

        let executor_name = self.executor_name.clone();

        let start_queue_limit = self.start_queue_limit;
        let join_handle = thread_executor
            .start(move || async move {
                let lt_executor = R::new_local_set_executor();
                // start local set executor on the executor's thread
                lt_executor
                    .run(async move |spawner| {
                        let mut spawner_bundle = new_actor_spawner_bundle::<R>(
                            &executor_name,
                            &spawner,
                            start_queue_limit,
                        );

                        // return mailbox callback to the caller
                        promise_resolver.resolve(spawner_bundle.mailbox_promise)?;

                        // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                        spawner_bundle.runner.run().await?;

                        Result::<(), ExecutorError>::Ok(())
                    })
                    .await
            })
            .await?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        // Wait for the executor to finish for half a second to ensure that it's started without errors
        // and ready to receive messages.
        let wait_res = join_handle.wait(Duration::from_millis(500)).await;
        if let Some(Err(executor_error)) = wait_res {
            return Err(executor_error);
        }

        // wait for both executor thread and task to start
        let spawner_mailbox = promise.wait().await?.wait().await?;
        let spawner_handle = ActorHandle::without_task(spawner_mailbox);

        let handle = ExecutorHandle::new(spawner_handle);

        Ok((handle, join_handle))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use v_async_runtime::AsyncRuntime;

    use crate::actor::{Actor, ActorFactory, ActorWithId};
    use crate::executor::Executor;
    use crate::executor::single_threaded_executor::SingleThreadedExecutor;
    use crate::message::{Envelope, HandleBy};
    use crate::utils::PromiseError;
    use crate::virtual_actor::VirtualActor;

    struct TestEnvelope;

    impl<R: AsyncRuntime> Envelope<R> for TestEnvelope {
        fn message_name(&self) -> crate::message::MessageName {
            "TestMessage"
        }

        fn supported_messages() -> std::collections::HashSet<crate::message::MessageName> {
            let mut res = HashSet::new();
            res.insert("TestMessage");
            res
        }
    }

    impl<R: AsyncRuntime> HandleBy<R, TestActor> for TestEnvelope {
        async fn handle_by(self, _actor: &mut TestActor) -> Result<(), PromiseError> {
            Ok(())
        }
    }

    struct TestVirtualActor;

    impl VirtualActor for TestVirtualActor {
        type Id = u8;

        fn name() -> crate::virtual_actor::ActorName {
            stringify!(TestVirtualActor)
        }

        type Envelope<R: AsyncRuntime> = TestEnvelope;
    }

    struct TestActor {
        id: u8,
    }

    impl<R: AsyncRuntime> ActorWithId<R, u8> for TestActor {
        fn id(&self) -> &u8 {
            &self.id
        }
    }

    impl<R: AsyncRuntime> Actor<R> for TestActor {
        type VirtualActor = TestVirtualActor;

        type Factory = TestActorFactory;

        fn name() -> crate::virtual_actor::ActorName {
            stringify!(TestActor)
        }
    }

    #[derive(Clone)]
    struct TestActorFactory;

    impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
        type Actor = TestActor;

        async fn create(&self, id: crate::actor::ActorId<R, Self::Actor>) -> Self::Actor {
            TestActor { id }
        }
    }

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn test_single_threaded_executor() {
        let mut executor =
            SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
        let (_, mut join_handle) = executor.start().await.expect("Failed to start executor");

        assert!(!join_handle.is_finished());

        join_handle
            .join()
            .expect("Failed to join executor")
            .expect("Executor finished with error");

        assert!(join_handle.is_finished());
    }
}
