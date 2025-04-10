use std::time::Duration;

use v_async_runtime::AsyncRuntime;

use crate::{
    cancellation_token::TokioCancellationToken, local_set_executor::TokioLocalSetExecutor,
    mpsc_channel::TokioMpscChannel, notify::TokioNotify, once_cell_async::TokioOnceCellAsync,
    oneshot_channel::TokioOneshotChannel, thread_executor::TokioThreadExecutor,
};

/// Tokio runtime implementation of the `v_async_runtime::Runtime` trait.
pub struct TokioRuntime;

impl AsyncRuntime for TokioRuntime {
    type OneshotChannel<T: Send> = TokioOneshotChannel<T>;
    type MpscChannel<T: Send> = TokioMpscChannel<T>;
    type ThreadExecutor = TokioThreadExecutor;
    type LocalSetExecutor = TokioLocalSetExecutor;
    type OnceCellAsync<T: Send + Sync + 'static> = TokioOnceCellAsync<T>;
    type Notify = TokioNotify;

    fn new_thread_executor(name: &str, stack_size: Option<usize>) -> Self::ThreadExecutor {
        TokioThreadExecutor::new(name, stack_size)
    }

    fn new_local_set_executor() -> Self::LocalSetExecutor {
        TokioLocalSetExecutor::default()
    }

    async fn sleep(wait_timeout: Duration) {
        tokio::time::sleep(wait_timeout).await;
    }

    type CancellationToken = TokioCancellationToken;

    fn new_cancellation_token() -> Self::CancellationToken {
        TokioCancellationToken::new()
    }

    fn new_notify() -> Self::Notify {
        TokioNotify::default()
    }
}
