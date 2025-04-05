use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use super::{RuntimeContext, cancellation::CancellationToken};

/// Actor context
pub struct ActorContext<R: AsyncRuntime> {
    runtime_context: RuntimeContext<R>,

    ct: CancellationToken<R>,
}

impl<R: AsyncRuntime> ActorContext<R> {
    /// Creates a new actor context
    #[must_use]
    pub fn new(runtime_context: &RuntimeContext<R>) -> Self {
        Self {
            runtime_context: runtime_context.clone(),
            ct: CancellationToken::<R>::default(),
        }
    }

    /// Returns the runtime context
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn runtime_context(&self) -> &RuntimeContext<R> {
        &self.runtime_context
    }

    /// Returns the cancellation token
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn ct(&self) -> &CancellationToken<R> {
        &self.ct
    }

    /// Waits for the cancellation of both tokens
    pub async fn wait_ct(&self) {
        self.ct.wait().or(self.runtime_context.ct().wait()).await;
    }
}
