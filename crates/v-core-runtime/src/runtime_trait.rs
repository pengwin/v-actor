use super::mpsc_channel::MpscChannel;
use super::oneshot_channel::OneshotChannel;
use super::{LocalSetExecutor, OnceCellAsync, ThreadExecutor};

/// A trait that defines the actor runtime.
pub trait Runtime: 'static {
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


    /// Creates a new thread executor with the given name and stack size.
    fn new_thread_executor(name: &str, stack_size: Option<usize>) -> Self::ThreadExecutor;
    /// Creates a new local set executor.
    fn new_local_set_executor() -> Self::LocalSetExecutor;
}

/// A type alias for the oneshot channel sender of the given runtime.
pub type RuntimeOneshotSender<R, T> =
    <<R as Runtime>::OneshotChannel<T> as OneshotChannel<T>>::Sender;


/// A type alias for the oneshot channel receiver of the given runtime.
pub type RuntimeOneshotReceiver<R, T> =
    <<R as Runtime>::OneshotChannel<T> as OneshotChannel<T>>::Receiver;

/// A type alias for the multiple-producer single-consumer channel sender of the given runtime.
pub type RuntimeMpscSender<R, T> = <<R as Runtime>::MpscChannel<T> as MpscChannel<T>>::Sender;

/// A type alias for the multiple-producer single-consumer channel receiver of the given runtime.
pub type RuntimeMpscReceiver<R, T> = <<R as Runtime>::MpscChannel<T> as MpscChannel<T>>::Receiver;
