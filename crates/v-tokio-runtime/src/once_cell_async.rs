use v_async_runtime::OnceCellAsync;

use tokio::sync::OnceCell;

pub struct TokioOnceCellAsync<T: Send + Sync> {
    inner: OnceCell<T>,
}

impl<T: Send + Sync + 'static> Default for TokioOnceCellAsync<T> {
    fn default() -> Self {
        Self {
            inner: OnceCell::default(),
        }
    }
}

impl<T: Send + Sync + 'static> OnceCellAsync<T> for TokioOnceCellAsync<T> {
    fn from(val: T) -> Self {
        Self {
            inner: OnceCell::from(val),
        }
    }

    fn get(&self) -> Option<&T> {
        self.inner.get()
    }

    #[allow(clippy::redundant_closure)]
    async fn get_or_init<F>(&self, f: F) -> &T
    where
        F: AsyncFnOnce() -> T,
    {
        self.inner.get_or_init(|| f()).await
    }

    #[allow(clippy::redundant_closure)]
    async fn get_or_try_init<E, F>(&self, f: F) -> Result<&T, E>
    where
        F: AsyncFnOnce() -> Result<T, E>,
    {
        self.inner.get_or_try_init(|| f()).await
    }

    fn take(&mut self) -> Option<T> {
        self.inner.take()
    }
}
