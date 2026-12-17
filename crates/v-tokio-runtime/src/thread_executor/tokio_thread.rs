use std::thread::JoinHandle;

use v_async_runtime::{ThreadExecutor, ThreadExecutorError};

pub struct TokioThreadExecutor {
    name: String,
    stack_size: Option<usize>,
}

impl TokioThreadExecutor {
    pub fn new(name: &str, stack_size: Option<usize>) -> Self {
        Self {
            name: name.to_string(),
            stack_size,
        }
    }
}

impl ThreadExecutor for TokioThreadExecutor {
    fn start<T, F, Fut>(
        self,
        f: F,
    ) -> Result<JoinHandle<Result<T, ThreadExecutorError>>, ThreadExecutorError>
    where
        T: Send + Sync + 'static,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + 'static,
    {
        let mut builder = std::thread::Builder::new().name(self.name);

        if let Some(stack_size) = self.stack_size {
            builder = builder.stack_size(stack_size);
        }

        let res = builder
            .spawn(move || {
                // create tokio runtime on the current thread
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(map_tokio_runtime_error)
                    .map_err(ThreadExecutorError::underlying_error)?;

                let fut = f();
                // run blocking call with future
                Ok(rt.block_on(fut))
            })
            .map_err(|io_error| ThreadExecutorError::thread_start_error(&io_error))?;

        Ok(res)
    }
}

#[allow(clippy::needless_pass_by_value)]
fn map_tokio_runtime_error(tokio_err: std::io::Error) -> ThreadExecutorError {
    let err_str = format!("TokioRuntimeError '{tokio_err:?}'");
    ThreadExecutorError::UnderlyingRuntimeError(err_str)
}
