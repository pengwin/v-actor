use std::sync::{Arc, Weak};

use parking_lot::RwLock;

type Inner<T> = Weak<T>;
type Lock<T> = RwLock<Inner<T>>;

/// Swappable weak reference.
pub struct Swappable<T> {
    inner: Arc<Lock<T>>,
}

impl<T> Default for Swappable<T> {
    fn default() -> Self {
        let weak_none: Inner<T> = Inner::<T>::default();
        let lock_none: Lock<T> = RwLock::new(weak_none);
        let inner = Arc::new(lock_none);
        Self { inner }
    }
}

impl<T> Clone for Swappable<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T> From<Inner<T>> for Swappable<T> {
    fn from(value: Inner<T>) -> Self {
        let lock = RwLock::new(value);
        let inner = Arc::new(lock);
        Self { inner }
    }
}

impl<T> From<Swappable<T>> for Inner<T> {
    fn from(val: Swappable<T>) -> Self {
        let guard = val.inner.write();
        guard.clone()
    }
}

impl<T> Swappable<T> {
    /// Upgrades the weak reference to a strong reference.
    #[must_use]
    pub fn map<K, F>(&self, mapper: F) -> Option<K>
    where
        F: FnOnce(&T) -> K,
    {
        let guard = self.inner.read();
        guard.upgrade().map(|arc| mapper(&arc)).or_else(|| None)
    }

    /// Returns a strong reference to the value, if it still exists.
    #[must_use]
    pub fn upgrade(&self) -> Option<Arc<T>> {
        self.inner.read().upgrade()
    }

    /// Swaps the weak reference with a new one
    ///
    /// # Returns copy of new weak reference
    ///
    /// # Panics
    ///
    /// Panics if the new weak reference is not exclusive and used elsewhere.
    pub fn swap<K>(&self, new_inner: K)
    where
        K: Into<Inner<T>>,
    {
        let mut write_guard = self.inner.write();
        *write_guard = new_inner.into();
    }
}
