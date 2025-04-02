use std::marker::PhantomData;

use crate::{
    OneshotChannel, OneshotReceiver, OneshotReceiverError, OneshotSender, OneshotSenderError,
};

pub struct EmptyOneshotSender<T> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> OneshotSender<T> for EmptyOneshotSender<T> {
    fn send(self, _value: T) -> Result<(), OneshotSenderError> {
        unimplemented!("EmptyOneshotSender::send")
    }
}

pub struct EmptyOneshotReceiver<T> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> OneshotReceiver<T> for EmptyOneshotReceiver<T> {
    async fn recv(self) -> Result<T, OneshotReceiverError> {
        unimplemented!("EmptyOneshotReceiver::recv")
    }
    
    fn try_recv(self) -> Result<Option<T>, OneshotReceiverError> {
        unimplemented!("EmptyOneshotReceiver::try_recv")
    }
}

pub struct EmptyOneshotChannel<T> {
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Send> OneshotChannel<T> for EmptyOneshotChannel<T> {
    type Sender = EmptyOneshotSender<T>;
    type Receiver = EmptyOneshotReceiver<T>;

    fn channel() -> (Self::Sender, Self::Receiver) {
        (
            EmptyOneshotSender::<T> { _t: PhantomData },
            EmptyOneshotReceiver::<T> { _t: PhantomData },
        )
    }
}
