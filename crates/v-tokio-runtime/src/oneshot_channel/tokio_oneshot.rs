use tokio::sync::oneshot::{Receiver, Sender};
use v_async_runtime::{
    OneshotChannel, OneshotReceiver, OneshotReceiverError, OneshotSender, OneshotSenderError,
};

pub struct TokioOneshotSender<T> {
    tx: Sender<T>,
}

impl<T: Send> OneshotSender<T> for TokioOneshotSender<T> {
    fn send(self, value: T) -> Result<(), OneshotSenderError> {
        self.tx
            .send(value)
            .map_err(|_| OneshotSenderError::ChannelError("Failed to send".to_string()))
    }
}

pub struct TokioOneshotReceiver<T> {
    rx: Receiver<T>,
}

impl<T: Send> OneshotReceiver<T> for TokioOneshotReceiver<T> {
    async fn recv(self) -> Result<T, OneshotReceiverError> {
        self.rx
            .await
            .map_err(|e| OneshotReceiverError::ChannelError(format!("{e}")))
    }
}

pub struct TokioOneshotChannel<T> {
    _t: std::marker::PhantomData<fn(T) -> T>,
}

impl<T: Send> OneshotChannel<T> for TokioOneshotChannel<T> {
    type Sender = TokioOneshotSender<T>;
    type Receiver = TokioOneshotReceiver<T>;

    fn channel() -> (Self::Sender, Self::Receiver) {
        let (tx, rx) = tokio::sync::oneshot::channel();
        (
            TokioOneshotSender::<T> { tx },
            TokioOneshotReceiver::<T> { rx },
        )
    }
}
