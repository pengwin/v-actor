use std::marker::PhantomData;

use crate::{MpscChannel, MpscReceiver, MpscSender, MpscSenderError};

#[derive(Default)]
pub struct EmptyMpscSender<T> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> Clone for EmptyMpscSender<T> {
    fn clone(&self) -> Self {
        Self { _t: PhantomData }
    }
}

impl<T: Send> MpscSender<T> for EmptyMpscSender<T> {
    async fn send(&self, _value: T) -> Result<(), MpscSenderError> {
        unimplemented!("EmptyMpscSender::send")
    }
}

pub struct EmptyMpscReceiver<T> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> MpscReceiver<T> for EmptyMpscReceiver<T> {
    async fn recv(&mut self) -> Option<T> {
        unimplemented!("EmptyMpscReceiver::recv")
    }
    
    fn try_recv(&mut self) -> Result<T, crate::MpscTryReceiverError> {
        unimplemented!("EmptyMpscReceiver::try_recv")
    }
}

pub struct EmptyMpscChannel<T> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> MpscChannel<T> for EmptyMpscChannel<T> {
    type Sender = EmptyMpscSender<T>;
    type Receiver = EmptyMpscReceiver<T>;

    fn channel(_size: usize) -> (Self::Sender, Self::Receiver) {
        (
            EmptyMpscSender::<T> { _t: PhantomData },
            EmptyMpscReceiver::<T> { _t: PhantomData },
        )
    }
}
