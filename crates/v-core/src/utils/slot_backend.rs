use std::hash::Hash;

use parking_lot::Mutex;
use scc::HashMap as SccHashMap;
use v_async_runtime::{AsyncRuntime, OneshotChannel, OneshotReceiver, OneshotSender};

use crate::DefaultRuntime;

/// The lock around the coordinator of a [`SlotRegistry`](super::SlotRegistry).
///
/// The only way in is [`SlotLock::with`], so a critical section is one closure and cannot
/// reach across an `.await`.
pub trait SlotLock<T> {
    /// Wraps `value`.
    fn new(value: T) -> Self;

    /// Runs `section` with exclusive access to the value.
    fn with<R>(&self, section: impl FnOnce(&mut T) -> R) -> R;
}

/// The read index of a [`SlotRegistry`](super::SlotRegistry): written only inside the
/// coordinator lock, read without it on the fast path.
pub trait SlotIndex<K, V> {
    /// Creates an empty index.
    fn new() -> Self;

    /// Returns the reference published for `key`.
    fn get(&self, key: &K) -> Option<V>;

    /// Whether a reference is published for `key`.
    fn contains(&self, key: &K) -> bool;

    /// Publishes `value` for `key`, replacing an earlier reference.
    fn publish(&self, key: K, value: V);

    /// Removes the reference published for `key`.
    fn unpublish(&self, key: &K);
}

/// The one-shot channels on which callers wait for the activation in flight.
pub trait SlotWaiters<V> {
    /// The end kept in the slot.
    type Tx: Send;
    /// The end the waiting caller holds.
    type Rx: Send;

    /// Creates the channel of one waiter.
    fn channel() -> (Self::Tx, Self::Rx);

    /// Wakes the waiter with the reference of the activated instance, or with `None` when
    /// the activation produced none.
    fn wake(tx: Self::Tx, value: Option<V>);

    /// Waits to be woken. Also `None` when the slot went away without waking.
    fn wait(rx: Self::Rx) -> impl Future<Output = Option<V>> + Send;
}

/// The synchronization primitives a [`SlotRegistry`](super::SlotRegistry) is built on.
///
/// Production uses [`DefaultBackend`]. Tests substitute primitives a schedule explorer can
/// see into, and run the same registry code under every interleaving it tries.
pub trait SlotBackend {
    /// Lock around the coordinator.
    type Lock<T>: SlotLock<T>;
    /// Read index from keys to references.
    type Index<K: Eq + Hash + Clone, V: Clone>: SlotIndex<K, V>;
    /// Channels of the waiting callers.
    type Waiters<V: Send>: SlotWaiters<V>;
}

/// `parking_lot::Mutex` for the coordinator and a lock-free `scc::HashMap` for the index.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultBackend;

impl SlotBackend for DefaultBackend {
    type Lock<T> = Mutex<T>;
    type Index<K: Eq + Hash + Clone, V: Clone> = SccHashMap<K, V>;
    type Waiters<V: Send> = RuntimeWaiters;
}

type Oneshot<V> = <DefaultRuntime as AsyncRuntime>::OneshotChannel<Option<V>>;

/// One-shot channels of the default async runtime.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuntimeWaiters;

impl<V: Send> SlotWaiters<V> for RuntimeWaiters {
    type Tx = <Oneshot<V> as OneshotChannel<Option<V>>>::Sender;
    type Rx = <Oneshot<V> as OneshotChannel<Option<V>>>::Receiver;

    fn channel() -> (Self::Tx, Self::Rx) {
        DefaultRuntime::new_oneshot::<Option<V>>()
    }

    fn wake(tx: Self::Tx, value: Option<V>) {
        let _ = tx.send(value);
    }

    async fn wait(rx: Self::Rx) -> Option<V> {
        rx.recv().await.ok().flatten()
    }
}

impl<T> SlotLock<T> for Mutex<T> {
    fn new(value: T) -> Self {
        Self::new(value)
    }

    fn with<R>(&self, section: impl FnOnce(&mut T) -> R) -> R {
        section(&mut self.lock())
    }
}

impl<K: Eq + Hash + Clone, V: Clone> SlotIndex<K, V> for SccHashMap<K, V> {
    fn new() -> Self {
        Self::new()
    }

    fn get(&self, key: &K) -> Option<V> {
        self.read_sync(key, |_, value| value.clone())
    }

    fn contains(&self, key: &K) -> bool {
        self.contains_sync(key)
    }

    fn publish(&self, key: K, value: V) {
        let _ = self.upsert_sync(key, value);
    }

    fn unpublish(&self, key: &K) {
        let _ = self.remove_sync(key);
    }
}
