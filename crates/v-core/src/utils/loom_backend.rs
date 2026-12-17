use std::{
    collections::HashMap,
    hash::Hash,
    marker::PhantomData,
    pin::Pin,
    sync::PoisonError,
    task::{Context, Poll, Waker},
};

use loom::sync::{Arc, Mutex, RwLock};

use super::{SlotBackend, SlotIndex, SlotLock, SlotWaiters};

/// Registry primitives of the loom model checker: the lock, the read index and the waiter
/// channels are all loom objects, so loom explores every ordering of their operations.
pub struct LoomBackend;

impl SlotBackend for LoomBackend {
    type Lock<T> = LoomLock<T>;
    type Index<K: Eq + Hash + Clone, V: Clone> = LoomIndex<K, V>;
    type Waiters<V: Send> = LoomWaiters<V>;
}

/// The coordinator lock.
pub struct LoomLock<T>(Mutex<T>);

impl<T> SlotLock<T> for LoomLock<T> {
    fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    fn with<R>(&self, section: impl FnOnce(&mut T) -> R) -> R {
        section(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The read index.
pub struct LoomIndex<K, V>(RwLock<HashMap<K, V>>);

impl<K: Eq + Hash + Clone, V: Clone> SlotIndex<K, V> for LoomIndex<K, V> {
    fn new() -> Self {
        Self(RwLock::new(HashMap::new()))
    }

    fn get(&self, key: &K) -> Option<V> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned()
    }

    fn contains(&self, key: &K) -> bool {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(key)
    }

    fn publish(&self, key: K, value: V) {
        let _ = self
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, value);
    }

    fn unpublish(&self, key: &K) {
        let _ = self
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }
}

enum Delivery<V> {
    Waiting,
    Woken(Option<V>),
    /// The value was taken, or the slot's end went away without waking.
    Closed,
}

struct Channel<V> {
    delivery: Delivery<V>,
    waker: Option<Waker>,
}

/// The slot's end of a waiter channel. Dropping it without waking closes the channel.
pub struct LoomWaiterTx<V>(Arc<Mutex<Channel<V>>>);

impl<V> LoomWaiterTx<V> {
    fn deliver(&self, delivery: Delivery<V>) {
        let waker = {
            let mut channel = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(channel.delivery, Delivery::Waiting) {
                channel.delivery = delivery;
            }
            channel.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<V> Drop for LoomWaiterTx<V> {
    fn drop(&mut self) {
        self.deliver(Delivery::Closed);
    }
}

/// The caller's end of a waiter channel.
pub struct LoomWaiterRx<V>(Arc<Mutex<Channel<V>>>);

impl<V> Future for LoomWaiterRx<V> {
    type Output = Option<V>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<V>> {
        let mut channel = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let delivery = std::mem::replace(&mut channel.delivery, Delivery::Closed);
        if matches!(delivery, Delivery::Waiting) {
            channel.delivery = Delivery::Waiting;
            channel.waker = Some(cx.waker().clone());
        }
        drop(channel);
        match delivery {
            Delivery::Waiting => Poll::Pending,
            Delivery::Woken(value) => Poll::Ready(value),
            Delivery::Closed => Poll::Ready(None),
        }
    }
}

/// One-shot waiter channels on loom primitives.
pub struct LoomWaiters<V>(PhantomData<V>);

impl<V: Send> SlotWaiters<V> for LoomWaiters<V> {
    type Tx = LoomWaiterTx<V>;
    type Rx = LoomWaiterRx<V>;

    fn channel() -> (Self::Tx, Self::Rx) {
        let channel = Arc::new(Mutex::new(Channel {
            delivery: Delivery::Waiting,
            waker: None,
        }));
        (LoomWaiterTx(Arc::clone(&channel)), LoomWaiterRx(channel))
    }

    fn wake(tx: Self::Tx, value: Option<V>) {
        tx.deliver(Delivery::Woken(value));
    }

    fn wait(rx: Self::Rx) -> impl Future<Output = Option<V>> + Send {
        rx
    }
}
