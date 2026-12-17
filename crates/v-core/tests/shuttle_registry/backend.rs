use std::{collections::HashMap, hash::Hash, sync::PoisonError};

use shuttle::sync::{Mutex, RwLock};
use v_core::utils::{RuntimeWaiters, SlotBackend, SlotIndex, SlotLock};

/// Registry primitives whose every acquisition is a scheduling point of shuttle, so the
/// explorer can switch threads around each critical section and each read of the index.
pub struct ShuttleBackend;

impl SlotBackend for ShuttleBackend {
    type Lock<T> = ShuttleLock<T>;
    type Index<K: Eq + Hash + Clone, V: Clone> = ShuttleIndex<K, V>;
    // The channels only pass a value and a waker; who runs next is up to shuttle anyway.
    type Waiters<V: Send> = RuntimeWaiters;
}

pub struct ShuttleLock<T>(Mutex<T>);

impl<T> SlotLock<T> for ShuttleLock<T> {
    fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    fn with<R>(&self, section: impl FnOnce(&mut T) -> R) -> R {
        section(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

pub struct ShuttleIndex<K, V>(RwLock<HashMap<K, V>>);

impl<K: Eq + Hash + Clone, V: Clone> SlotIndex<K, V> for ShuttleIndex<K, V> {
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
