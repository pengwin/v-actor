use std::{future::Future, marker::PhantomData, thread::JoinHandle};

use crate::{
    AsyncRuntime, CancellationToken, LocalSetExecutor, LocalSpawner, LocalTaskHandle,
    LocalTaskHandleError, Notify, ThreadExecutor, ThreadExecutorError,
    once_cell_async::OnceCellAsync,
};

use super::{mpsc_channel::EmptyMpscChannel, oneshot_channel::EmptyOneshotChannel};

/// An empty runtime implementation with unimplemented traits. Just to fulfill the compilation requirements for test.
pub struct UnimplementedRuntime;

impl AsyncRuntime for UnimplementedRuntime {
    type OneshotChannel<T: Send> = EmptyOneshotChannel<T>;
    type MpscChannel<T: Send> = EmptyMpscChannel<T>;
    type ThreadExecutor = EmptyThreadExecutor;
    type LocalSetExecutor = EmptyLocalSetExecutor;
    type OnceCellAsync<T: Send + Sync + 'static> = EmptyOnceCellAsync<T>;
    type Notify = EmptyNotify;

    fn new_thread_executor(_: &str, _: Option<usize>) -> Self::ThreadExecutor {
        EmptyThreadExecutor
    }

    fn new_local_set_executor() -> Self::LocalSetExecutor {
        EmptyLocalSetExecutor
    }

    async fn sleep(_: std::time::Duration) {
        unimplemented!("UnimplementedRuntime::wait")
    }

    type CancellationToken = EmptyCancellationToken;

    fn new_cancellation_token() -> Self::CancellationToken {
        EmptyCancellationToken
    }

    fn new_notify() -> Self::Notify {
        EmptyNotify
    }
}

#[derive(Clone)]
pub struct EmptyCancellationToken;

impl CancellationToken for EmptyCancellationToken {
    fn cancel(&self) {
        unimplemented!("EmptyCancellationToken::cancel")
    }

    fn is_cancelled(&self) -> bool {
        unimplemented!("EmptyCancellationToken::is_cancelled")
    }

    async fn wait(&self) {
        unimplemented!("EmptyCancellationToken::wait")
    }
}

pub struct EmptyOnceCellAsync<T: Send> {
    _t: std::marker::PhantomData<fn(T) -> T>,
}

impl<T: Send + 'static> Default for EmptyOnceCellAsync<T> {
    fn default() -> Self {
        Self { _t: PhantomData }
    }
}

impl<T: Send + Sync + 'static> OnceCellAsync<T> for EmptyOnceCellAsync<T> {
    fn get(&self) -> Option<&T> {
        unimplemented!("EmptyOnceCellAsync::get")
    }

    fn take(&mut self) -> Option<T> {
        unimplemented!("EmptyOnceCellAsync::take")
    }

    fn from(_: T) -> Self {
        unimplemented!("EmptyOnceCellAsync::with_value")
    }

    #[allow(clippy::manual_async_fn)]
    fn get_or_init<F>(&self, _: F) -> impl Future<Output = &T>
    where
        F: AsyncFnOnce() -> T,
    {
        async { unimplemented!("EmptyOnceCellAsync::get_or_init") }
    }

    #[allow(clippy::manual_async_fn)]
    fn get_or_try_init<E, F>(&self, _: F) -> impl Future<Output = Result<&T, E>>
    where
        F: AsyncFnOnce() -> Result<T, E>,
    {
        async { unimplemented!("EmptyOnceCellAsync::get_or_try_init") }
    }
}

pub struct EmptyThreadExecutor;

impl ThreadExecutor for EmptyThreadExecutor {
    async fn start<T, S>(
        self,
        _: S,
    ) -> Result<JoinHandle<Result<T, ThreadExecutorError>>, ThreadExecutorError>
    where
        T: Send + 'static,
        S: AsyncFnOnce() -> T + 'static,
    {
        unimplemented!("EmptyThreadExecutor::start")
    }
}

pub struct EmptyLocalSetExecutor;

impl LocalSetExecutor for EmptyLocalSetExecutor {
    type Spawner = EmptyLocalSpawner;

    async fn run<T, S>(self, _: S) -> T
    where
        T: Send + 'static,
        S: AsyncFnOnce(Self::Spawner) -> T + 'static,
    {
        unimplemented!("EmptyLocalSetExecutor::run")
    }
}

#[derive(Clone)]
pub struct EmptyLocalSpawner;

impl LocalSpawner for EmptyLocalSpawner {
    fn spawn_local<T, F>(&self, _: F) -> Self::TaskHandle<T>
    where
        F: std::future::Future<Output = T> + 'static,
        T: Send + 'static,
    {
        unimplemented!("EmptyLocalSpawner::spawn_local")
    }

    type TaskHandle<T: Send> = EmptyTaskHandle<T>;
}

pub struct EmptyTaskHandle<T: Send> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> EmptyTaskHandle<T> {
    pub fn new() -> Self {
        Self { _t: PhantomData }
    }
}

impl<T: Send> Default for EmptyTaskHandle<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Send> LocalTaskHandle<T> for EmptyTaskHandle<T> {
    fn is_finished(&self) -> bool {
        unimplemented!("EmptyTaskHandle::is_finished")
    }

    async fn join(self) -> Result<T, LocalTaskHandleError> {
        unimplemented!("EmptyTaskHandle::wait_for_finish")
    }
}

pub struct EmptyNotify;

impl Notify for EmptyNotify {
    fn notify(&self) {
        unimplemented!("EmptyNotify::notify")
    }

    async fn wait(&self) {
        unimplemented!("EmptyNotify::wait")
    }
}
