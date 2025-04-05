use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use super::{cancellation::CancellationToken, config::RuntimeConfig};

/// Runtime context
pub struct RuntimeContext<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> Default for RuntimeContext<R> {
    fn default() -> Self {
        Self::new(RuntimeConfig::default(), CancellationToken::default())
    }
}

impl<R: AsyncRuntime> RuntimeContext<R> {
    /// Creates a new runtime context
    pub(crate) fn new(config: RuntimeConfig, ct: CancellationToken<R>) -> Self {
        Self {
            inner: Arc::new(Inner { config, ct }),
        }
    }

    /// Returns the runtime configuration
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn config(&self) -> &RuntimeConfig {
        &self.inner.config
    }

    /// Returns the runtime cancellation token
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn ct(&self) -> &CancellationToken<R> {
        &self.inner.ct
    }
}

impl<R: AsyncRuntime> Clone for RuntimeContext<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct Inner<R: AsyncRuntime> {
    /// Runtime configuration
    config: RuntimeConfig,

    /// Runtime cancellation token
    ct: CancellationToken<R>,
}
