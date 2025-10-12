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

    /// Swaps the weak reference with a new one
    ///
    /// # Returns copy of new weak reference
    ///
    /// # Panics
    ///
    /// Panics if the new weak reference is not exclusive and used elsewhere.
    pub fn swap<K>(&self, new_inner: K) where K: Into<Inner<T>> {
        let mut write_guard = self.inner.write();
        *write_guard = new_inner.into();
    }
}

#[cfg(test)]
#[allow(clippy::redundant_closure_for_method_calls)]
mod tests {
    use super::*;

    #[test]
    fn should_create_default_swappable() {
        // arrange
        // act
        let swappable: Swappable<String> = Swappable::default();
        
        // assert
        assert!(swappable.map(|v| v.clone()).is_none());
    }

    #[test]
    fn should_clone_swappable() {
        // arrange
        let value = Arc::new(42);
        let weak = Arc::downgrade(&value);
        let swappable = Swappable::from(weak);
        
        // act
        let cloned = swappable.clone();

        // assert
        let swappable_upgraded = swappable.map(|v| *v);
        let cloned_upgraded = cloned.map(|v| *v);
        
        assert!(swappable_upgraded.is_some());
        assert!(cloned_upgraded.is_some());
        
        if let (Some(s), Some(c)) = (swappable_upgraded, cloned_upgraded) {
            assert_eq!(s, c);
            assert_eq!(s, 42);
        }
    }

    #[test]
    fn should_create_from_weak() {
        // arrange
        let value = Arc::new(String::from("test"));
        let weak = Arc::downgrade(&value);
        
        // act
        let swappable = Swappable::from(weak);

        // assert
        let upgraded = swappable.map(|v| v.clone());
        assert!(upgraded.is_some());
        if let Some(val) = upgraded {
            assert_eq!(val, "test");
        }
    }

    #[test]
    fn should_convert_to_weak() {
        // arrange
        let value = Arc::new(123);
        let weak = Arc::downgrade(&value);
        let swappable = Swappable::from(weak);

        // act
        let converted: Weak<i32> = swappable.into();
        
        // assert
        let upgraded = converted.upgrade();
        assert!(upgraded.is_some());
        if let Some(val) = upgraded {
            assert_eq!(val, value);
        }
    }

    #[test]
    fn should_upgrade_to_strong_reference() {
        // arrange
        let value = Arc::new(vec![1, 2, 3]);
        let weak = Arc::downgrade(&value);
        let swappable = Swappable::from(weak);

        // act
        let upgraded = swappable.map(|v| v.clone());
        
        // assert
        assert!(upgraded.is_some());
        if let Some(val) = upgraded {
            assert_eq!(*val, vec![1, 2, 3]);
        }
    }

    #[test]
    fn should_return_none_when_value_dropped() {
        // arrange
        let swappable: Swappable<String>;
        {
            let value = Arc::new(String::from("temporary"));
            let weak = Arc::downgrade(&value);
            swappable = Swappable::from(weak);
            assert!(swappable.map(|v| v.clone()).is_some());
        } // value is dropped here

        // act
        let result = swappable.map(|v| v.clone());

        // assert
        assert!(result.is_none());
    }

    #[test]
    fn should_map_value() {
        // arrange
        let value = Arc::new(String::from("hello"));
        let weak = Arc::downgrade(&value);
        let swappable = Swappable::from(weak);

        // act
        let length = swappable.map(String::len);
        
        // assert
        assert_eq!(length, Some(5));
    }

    #[test]
    fn should_return_none_when_map_on_dropped_value() {
        // arrange
        let swappable: Swappable<String>;
        {
            let value = Arc::new(String::from("temporary"));
            let weak = Arc::downgrade(&value);
            swappable = Swappable::from(weak);
        }

        // act
        let result = swappable.map(String::len);
        
        // assert
        assert!(result.is_none());
    }

    #[test]
    fn should_swap_weak_reference() {
        // arrange
        let value1 = Arc::new(100);
        let value2 = Arc::new(200);
        let weak1 = Arc::downgrade(&value1);
        let weak2 = Arc::downgrade(&value2);
        let swappable = Swappable::from(weak1);
        
        let upgraded = swappable.map(|v| *v);
        assert!(upgraded.is_some());
        if let Some(val) = upgraded {
            assert_eq!(val, 100);
        }

        // act
        swappable.swap(weak2);
        
        // assert
        let upgraded = swappable.map(|v| *v);
        assert!(upgraded.is_some());
        if let Some(val) = upgraded {
            assert_eq!(val, 200);
        }
    }

    #[test]
    fn should_swap_to_none() {
        // arrange
        let value = Arc::new(String::from("test"));
        let weak = Arc::downgrade(&value);
        let swappable = Swappable::from(weak);
        assert!(swappable.map(|v| v.clone()).is_some());

        // act
        let empty_weak: Weak<String> = Weak::new();
        swappable.swap(empty_weak);

        // assert
        assert!(swappable.map(|v| v.clone()).is_none());
    }

    #[test]
    fn should_maintain_consistency_across_clones_after_swap() {
        // arrange
        let value1 = Arc::new(10);
        let value2 = Arc::new(20);
        let weak1 = Arc::downgrade(&value1);
        let weak2 = Arc::downgrade(&value2);
        let swappable1 = Swappable::from(weak1);
        let swappable2 = swappable1.clone();

        let upgraded1 = swappable1.map(|v| *v);
        let upgraded2 = swappable2.map(|v| *v);
        assert!(upgraded1.is_some());
        assert!(upgraded2.is_some());
        if let (Some(v1), Some(v2)) = (upgraded1, upgraded2) {
            assert_eq!(v1, 10);
            assert_eq!(v2, 10);
        }

        // act
        swappable1.swap(weak2);

        // assert
        // Both should see the new value since they share the inner Arc<RwLock>
        let upgraded1 = swappable1.map(|v| *v);
        let upgraded2 = swappable2.map(|v| *v);
        assert!(upgraded1.is_some());
        assert!(upgraded2.is_some());
        if let (Some(v1), Some(v2)) = (upgraded1, upgraded2) {
            assert_eq!(v1, 20);
            assert_eq!(v2, 20);
        }
    }

    #[test]
    fn should_handle_multiple_upgrades() {
        // arrange
        let value = Arc::new(String::from("multi"));
        let weak = Arc::downgrade(&value);
        let swappable = Swappable::from(weak);

        // act
        let upgraded1 = swappable.map(|v| v.clone());
        let upgraded2 = swappable.map(|v| v.clone());
        let upgraded3 = swappable.map(|v| v.clone());

        // assert
        assert!(upgraded1.is_some());
        assert!(upgraded2.is_some());
        assert!(upgraded3.is_some());
        
        if let Some(val) = upgraded1 {
            assert_eq!(val, "multi");
        }
    }

    #[test]
    fn should_map_with_complex_transformation() {
        // arrange
        #[derive(Debug, PartialEq)]
        struct Person {
            name: String,
            age: u32,
        }

        let person = Arc::new(Person {
            name: String::from("Alice"),
            age: 30,
        });
        let weak = Arc::downgrade(&person);
        let swappable = Swappable::from(weak);

        // act
        let name = swappable.map(|p| p.name.clone());
        let is_adult = swappable.map(|p| p.age >= 18);

        // assert
        assert_eq!(name, Some(String::from("Alice")));
        assert_eq!(is_adult, Some(true));
    }
}


