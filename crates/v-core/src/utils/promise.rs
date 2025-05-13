use v_async_runtime::{
    AsyncRuntime, OneshotReceiver, OneshotReceiverError, OneshotSender, OneshotSenderError,
    RuntimeOneshotReceiver, RuntimeOneshotSender,
};

use crate::DefaultRuntime;

/// Represents an error which can occur while resolving a promise
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum PromiseError {
    /// Already awaited
    #[error("Promise already awaited")]
    AlreadyAwaited,
    /// Unable to resolve promise
    #[error("Unable to wait fro promise: {0}")]
    Wait(#[from] OneshotReceiverError),
    /// Unable to send promise
    #[error("Unable to send promise: {0}")]
    Resolve(#[from] OneshotSenderError),
}

/// Represents a value which can be resolved later
pub struct Promise<R: AsyncRuntime, T: Send> {
    rx: Option<RuntimeOneshotReceiver<R, T>>,
}

impl<R: AsyncRuntime, T: Send> Promise<R, T> {
    /// Creates a new promise
    #[must_use]
    pub fn new() -> (PromiseResolver<R, T>, Self) {
        let (tx, rx) = DefaultRuntime::new_oneshot();
        (PromiseResolver::new(tx), Self { rx: Some(rx) })
    }

    /// Wait for the promise to be resolved
    ///
    /// # Errors
    ///
    /// If the promise was already awaited, or if the promise was not resolved
    pub async fn wait(mut self) -> Result<T, PromiseError> {
        let rx = self.rx.take().ok_or(PromiseError::AlreadyAwaited)?;
        let res = rx.recv().await?;

        Ok(res)
    }
}

/// Represents a resolver for a promise
pub struct PromiseResolver<R: AsyncRuntime, T: Send> {
    tx: RuntimeOneshotSender<R, T>,
}

impl<R: AsyncRuntime, T: Send> PromiseResolver<R, T> {
    /// Creates a new promise resolver
    const fn new(tx: RuntimeOneshotSender<R, T>) -> Self {
        Self { tx }
    }

    /// Resolves the promise with the given value
    ///
    /// # Errors
    ///
    /// If the promise was already awaited, or if the promise was not resolved
    pub fn resolve(self, value: T) -> Result<(), PromiseError> {
        self.tx.send(value)?;
        Ok(())
    }
}
