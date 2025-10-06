use std::time::Duration;

use crate::{CancellationHandle, LocalSpawner, Notify};

use super::mpsc_channel::MpscChannel;
use super::oneshot_channel::OneshotChannel;
use super::{LocalSetExecutor, OnceCellAsync, ThreadExecutor};

/// A trait that defines the async runtime.
pub trait AsyncRuntime: Send + Sync + 'static {
    /// The name of the runtime.
    fn name() -> &'static str;
    /// The type of the oneshot channel.
    type OneshotChannel<T: Send>: OneshotChannel<T>;
    /// The type of the multiple-producer single-consumer channel.
    type MpscChannel<T: Send>: MpscChannel<T>;
    /// The type of the thread executor.
    type ThreadExecutor: ThreadExecutor;
    /// The type of the local set executor.
    type LocalSetExecutor: LocalSetExecutor;
    /// The type of the once cell async.
    type OnceCellAsync<T: Send + Sync + 'static>: OnceCellAsync<T>;
    /// Cancellation token handle.
    type CancellationHandle: CancellationHandle + 'static;
    /// Notify type.
    type Notify: Notify + 'static;

    /// Pause execution for the given duration.
    fn sleep(wait_timeout: Duration) -> impl Future<Output = ()> + Send;

    /// Creates a new thread executor with the given name and stack size.
    fn new_thread_executor(name: &str, stack_size: Option<usize>) -> Self::ThreadExecutor;

    /// Schedules a task to be executed on the current thread.
    /// This is a non-blocking call.
    /// The task will be executed in the context of the current thread.
    fn schedule_local_task<T: Send + 'static, Fut: Future<Output = T> + 'static>(
        task: impl FnOnce() -> Fut + Send + 'static,
    ) -> RuntimeLocalTaskHandle<Self, T>;

    /// Creates a new oneshot channel.
    #[must_use]
    fn new_oneshot<T: Send>() -> (
        RuntimeOneshotSender<Self, T>,
        RuntimeOneshotReceiver<Self, T>,
    ) {
        Self::OneshotChannel::<T>::channel()
    }

    /// Creates new cancellation handle.
    fn new_cancellation_handle() -> Self::CancellationHandle;

    /// Creates a new notify.
    fn new_notify() -> Self::Notify;
}

/// A type alias for the oneshot channel sender of the given runtime.
pub type RuntimeOneshotSender<R, T> =
    <<R as AsyncRuntime>::OneshotChannel<T> as OneshotChannel<T>>::Sender;

/// A type alias for the oneshot channel receiver of the given runtime.
pub type RuntimeOneshotReceiver<R, T> =
    <<R as AsyncRuntime>::OneshotChannel<T> as OneshotChannel<T>>::Receiver;

/// A type alias for the multiple-producer single-consumer channel sender of the given runtime.
pub type RuntimeMpscSender<R, T> = <<R as AsyncRuntime>::MpscChannel<T> as MpscChannel<T>>::Sender;

/// A type alias for the multiple-producer single-consumer channel receiver of the given runtime.
pub type RuntimeMpscReceiver<R, T> =
    <<R as AsyncRuntime>::MpscChannel<T> as MpscChannel<T>>::Receiver;

/// A type alias for the local task handle type
pub type RuntimeLocalTaskHandle<R, T> =
    <<<R as AsyncRuntime>::LocalSetExecutor as LocalSetExecutor>::Spawner as LocalSpawner>::TaskHandle<
        T,
    >;

/// A type alias for the thread executor of the given runtime.
pub type RuntimeOnceCellAsync<R, T> = <R as AsyncRuntime>::OnceCellAsync<T>;
