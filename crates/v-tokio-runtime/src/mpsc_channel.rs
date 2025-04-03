use tokio::sync::mpsc::{Receiver, Sender};
use v_async_runtime::{MpscChannel, MpscReceiver, MpscSender, MpscSenderError};

pub struct TokioMpscSender<T> {
    tx: Sender<T>,
}

impl<T: Send> Clone for TokioMpscSender<T> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
        }
    }
}

impl<T: Send> MpscSender<T> for TokioMpscSender<T> {
    async fn send(&self, value: T) -> Result<(), MpscSenderError> {
        self.tx
            .send(value)
            .await
            .map_err(|e| MpscSenderError::ChannelError(format!("{e}")))
    }
}

pub struct TokioMpscReceiver<T> {
    rx: Receiver<T>,
}

impl<T: Send> MpscReceiver<T> for TokioMpscReceiver<T> {
    async fn recv(&mut self) -> Option<T> {
        self.rx.recv().await
    }
}

pub struct TokioMpscChannel<T> {
    _t: std::marker::PhantomData<fn(T) -> T>,
}

impl<T: Send> MpscChannel<T> for TokioMpscChannel<T> {
    type Sender = TokioMpscSender<T>;
    type Receiver = TokioMpscReceiver<T>;

    fn channel(size: usize) -> (Self::Sender, Self::Receiver) {
        let (tx, rx) = tokio::sync::mpsc::channel(size);
        (TokioMpscSender::<T> { tx }, TokioMpscReceiver::<T> { rx })
    }
}
