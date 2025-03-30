use std::{future::Future, marker::PhantomData, thread::JoinHandle};

use crate::{
    once_cell_async::OnceCellAsync, LocalSetExecutor, LocalSpawner, Runtime, ThreadExecutor, ThreadExecutorError
};

use super::{mpsc_channel::EmptyMpscChannel, oneshot_channel::EmptyOneshotChannel};

/// An empty runtime implementation with unimplemented traits. Just to fulfill the compilation requirements for test.
pub struct UnimplementedRuntime;

impl Runtime for UnimplementedRuntime {
    type OneshotChannel<T: Send> = EmptyOneshotChannel<T>;
    type MpscChannel<T: Send> = EmptyMpscChannel<T>;
    type ThreadExecutor = EmptyThreadExecutor;
    type LocalSetExecutor = EmptyLocalSetExecutor;
    type OnceCellAsync<T: Send + Sync + 'static> = EmptyOnceCellAsync<T>;

    fn new_thread_executor(_: &str, _: Option<usize>) -> Self::ThreadExecutor {
        EmptyThreadExecutor
    }

    fn new_local_set_executor() -> Self::LocalSetExecutor {
        EmptyLocalSetExecutor
    }
}

pub struct EmptyOnceCellAsync<T: Send> {
    _t: std::marker::PhantomData<fn(T) -> T>,
}

impl<T: Send + Sync + 'static> Default for EmptyOnceCellAsync<T> {
    fn default() -> Self {
        Self {
            _t: PhantomData,
        }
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
    fn start<T, S>(self, _: S) -> Result<JoinHandle<Result<T, ThreadExecutorError>>, ThreadExecutorError>
    where
        T: Send + 'static,
        S: AsyncFnOnce() -> T + 'static,
    {
        unimplemented!("EmptyThreadExecutor::run")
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
    fn spawn_local<F>(&self, _: F)
    where
        F: std::future::Future<Output = ()> + 'static,
    {
        unimplemented!("EmptyLocalSpawner::spawn_local")
    }
}
