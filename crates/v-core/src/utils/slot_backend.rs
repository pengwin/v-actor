use std::hash::Hash;

use parking_lot::Mutex;
use scc::HashMap as SccHashMap;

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

/// The synchronization primitives a [`SlotRegistry`](super::SlotRegistry) is built on.
///
/// Production uses [`DefaultBackend`]. Tests substitute primitives a schedule explorer can
/// see into, and run the same registry code under every interleaving it tries.
pub trait SlotBackend {
    /// Lock around the coordinator.
    type Lock<T>: SlotLock<T>;
    /// Read index from keys to references.
    type Index<K: Eq + Hash + Clone, V: Clone>: SlotIndex<K, V>;
}

/// `parking_lot::Mutex` for the coordinator and a lock-free `scc::HashMap` for the index.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultBackend;

impl SlotBackend for DefaultBackend {
    type Lock<T> = Mutex<T>;
    type Index<K: Eq + Hash + Clone, V: Clone> = SccHashMap<K, V>;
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
