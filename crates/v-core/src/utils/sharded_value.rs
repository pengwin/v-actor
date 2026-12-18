use std::{
    num::NonZeroUsize,
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use crossbeam_utils::CachePadded;
use parking_lot::RwLock;

/// Shards of one value: one per thread the machine runs at once, the most threads that read
/// it at the same time.
static SHARDS: LazyLock<usize> =
    LazyLock::new(|| thread::available_parallelism().map_or(1, NonZeroUsize::get));

/// Hands out numbers to threads in turn; a thread reads the shard of its number.
static NEXT_THREAD: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static THREAD: usize = NEXT_THREAD.fetch_add(1, Ordering::Relaxed);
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
            shards: (0..*SHARDS)
                .map(|_| CachePadded::new(RwLock::new(value.clone())))
                .collect(),
        }
    }

    /// Reads the copy of the shard of the current thread.
    pub fn read<R>(&self, reader: impl FnOnce(&T) -> R) -> R {
        let shard = THREAD.with(|thread| *thread) % self.shards.len();
        reader(&self.shards[shard].read())
    }

    /// Replaces every copy.
    pub fn set(&self, value: &T) {
        for shard in &self.shards {
            *shard.write() = value.clone();
        }
    }
}
