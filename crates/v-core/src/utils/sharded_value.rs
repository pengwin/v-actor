use std::sync::atomic::{AtomicUsize, Ordering};

use crossbeam_utils::CachePadded;
use parking_lot::RwLock;

/// Shards of one value: enough that threads seldom share one, few enough to keep it small.
const SHARDS: usize = 8;

/// Hands out shard numbers to threads in turn.
static NEXT_SHARD: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static SHARD: usize = NEXT_SHARD.fetch_add(1, Ordering::Relaxed) % SHARDS;
}

/// A value read often from many threads and replaced seldom.
///
/// A read of a lock writes its reader count, so readers of one lock on other threads take its
/// cache line from each other. Here each shard holds its own copy under its own lock, on cache
/// lines of its own, and a thread reads the copy of its shard. A write replaces every copy, one
/// shard after the other: a reader may still see the old value for a moment.
pub struct ShardedValue<T> {
    shards: Box<[CachePadded<RwLock<T>>]>,
}

impl<T: Clone> ShardedValue<T> {
    /// Creates the shards, each with a copy of the value.
    #[must_use]
    pub fn new(value: &T) -> Self {
        Self {
            shards: (0..SHARDS)
                .map(|_| CachePadded::new(RwLock::new(value.clone())))
                .collect(),
        }
    }

    /// Reads the copy of the shard of the current thread.
    pub fn read<R>(&self, reader: impl FnOnce(&T) -> R) -> R {
        let shard = SHARD.with(|shard| *shard);
        reader(&self.shards[shard].read())
    }

    /// Replaces every copy.
    pub fn set(&self, value: &T) {
        for shard in &self.shards {
            *shard.write() = value.clone();
        }
    }
}
