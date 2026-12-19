use std::sync::atomic::{AtomicUsize, Ordering};

use parking_lot::Mutex;

/// One handled message: who sent it, its sequence number from that sender, and the instance
/// and thread that handled it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub sender: u32,
    pub sequence: u64,
    pub instance: usize,
    pub thread: String,
}

/// What every instance of the journal actor handled, and how many instances lived at once.
#[derive(Default)]
pub struct Journal {
    pub records: Mutex<Vec<Record>>,
    constructed: AtomicUsize,
    live: AtomicUsize,
    max_live: AtomicUsize,
}

impl Journal {
    /// Counts a new instance and returns its number, from 1.
    pub fn on_constructed(&self) -> usize {
        let live = self.live.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_live.fetch_max(live, Ordering::SeqCst);
        self.constructed.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn on_dropped(&self) {
        self.live.fetch_sub(1, Ordering::SeqCst);
    }

    /// Writes a handled message, with the thread that handles it: for an actor, its executor.
    pub fn append(&self, sender: u32, sequence: u64, instance: usize) {
        let thread = std::thread::current()
            .name()
            .map_or_else(String::new, ToString::to_string);
        self.records.lock().push(Record {
            sender,
            sequence,
            instance,
            thread,
        });
    }

    /// Instances created so far.
    pub fn constructed(&self) -> usize {
        self.constructed.load(Ordering::SeqCst)
    }

    /// Instances alive now.
    pub fn live(&self) -> usize {
        self.live.load(Ordering::SeqCst)
    }

    /// Most instances that lived at the same time.
    pub fn max_live(&self) -> usize {
        self.max_live.load(Ordering::SeqCst)
    }

    /// The sequence numbers of `sender`, in the order they were handled.
    pub fn sequences_of(&self, sender: u32) -> Vec<u64> {
        self.records
            .lock()
            .iter()
            .filter(|record| record.sender == sender)
            .map(|record| record.sequence)
            .collect()
    }

    /// Threads that handled messages, in the order they first did.
    pub fn threads(&self) -> Vec<String> {
        let mut threads: Vec<String> = Vec::new();
        for record in self.records.lock().iter() {
            if !threads.contains(&record.thread) {
                threads.push(record.thread.clone());
            }
        }
        threads
    }
}
