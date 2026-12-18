use std::{
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
};

use tokio::sync::mpsc::{
    Receiver, Sender,
    error::{TryRecvError, TrySendError},
};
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
    async fn send(&self, value: T) -> Result<(), (T, MpscSenderError)> {
        self.tx.send(value).await.map_err(|e| {
            let err = MpscSenderError::ChannelError(format!("{e}"));
            (e.0, err)
        })
    }

    fn try_send(&self, value: T) -> Result<(), T> {
        self.tx.try_send(value).map_err(|err| match err {
            TrySendError::Full(value) | TrySendError::Closed(value) => value,
        })
    }

    async fn send_until<C>(&self, value: T, cancel: C) -> Result<(), (T, MpscSenderError)>
    where
        C: Future<Output = ()> + Send,
    {
        let mut reserve = pin!(self.tx.reserve());
        let mut cancel = pin!(cancel);
        // A cancellation wins over room in the channel: nothing is sent once it completed.
        let reserved = poll_fn(|cx| {
            if cancel.as_mut().poll(cx).is_ready() {
                return Poll::Ready(None);
            }
            reserve.as_mut().poll(cx).map(Some)
        })
        .await;

        match reserved {
            Some(Ok(permit)) => {
                permit.send(value);
                Ok(())
            }
            Some(Err(err)) => Err((value, MpscSenderError::ChannelError(format!("{err}")))),
            None => Err((value, MpscSenderError::Cancelled)),
        }
    }
}

pub struct TokioMpscReceiver<T> {
    rx: Receiver<T>,
}

impl<T: Send> MpscReceiver<T> for TokioMpscReceiver<T> {
    async fn recv(&mut self) -> Option<T> {
        self.rx.recv().await
    }

    fn try_recv(&mut self) -> Result<T, v_async_runtime::MpscTryReceiverError> {
        self.rx.try_recv().map_err(|e| match e {
            TryRecvError::Empty => v_async_runtime::MpscTryReceiverError::Empty,
            TryRecvError::Disconnected => v_async_runtime::MpscTryReceiverError::Closed,
        })
    }

    fn close(&mut self) {
        self.rx.close();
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
