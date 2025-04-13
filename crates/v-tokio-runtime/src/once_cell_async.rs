use v_async_runtime::OnceCellAsync;

use tokio::sync::OnceCell;

pub struct TokioOnceCellAsync<T: Send + Sync + 'static> {
    inner: OnceCell<T>,
}

impl<T: Send + Sync> Default for TokioOnceCellAsync<T> {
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

    async fn get_or_init<F, Fut>(&self, f: F) -> &T
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = T> + Send,
    {
        self.inner.get_or_init(f).await
    }

    async fn get_or_try_init<E, F, Fut>(&self, f: F) -> Result<&T, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>> + Send,
    {
        self.inner.get_or_try_init(f).await
    }

    fn take(&mut self) -> Option<T> {
        self.inner.take()
    }
}
