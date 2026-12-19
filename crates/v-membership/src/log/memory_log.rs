use std::{cell::RefCell, collections::BTreeMap, fmt::Debug, io, ops::RangeBounds, rc::Rc};

use openraft::{RaftLogReader, entry::RaftEntry, storage::RaftLogStorage};

use crate::types::{Entry, IoFlushed, LogId, LogState, MembershipTypes, Vote};

/// The Raft log, the vote and the commit index of the local node, kept in memory.
///
/// Everything is lost when the process stops: the node then comes back as a new incarnation
/// with an empty log. Openraft runs on one thread here, so the log is shared through `Rc`.
#[derive(Debug, Default)]
pub struct MemoryLog {
    last_purged: RefCell<Option<LogId>>,
    entries: RefCell<BTreeMap<u64, Entry>>,
    committed: RefCell<Option<LogId>>,
    vote: RefCell<Option<Vote>>,
}

impl RaftLogReader<MembershipTypes> for Rc<MemoryLog> {
    async fn try_get_log_entries<RB: RangeBounds<u64> + Clone + Debug>(
        &mut self,
        range: RB,
    ) -> Result<Vec<Entry>, io::Error> {
        Ok(self
            .entries
            .borrow()
            .range(range)
            .map(|(_, entry)| entry.clone())
            .collect())
    }

    async fn read_vote(&mut self) -> Result<Option<Vote>, io::Error> {
        Ok(self.vote.borrow().clone())
    }
}

impl RaftLogStorage<MembershipTypes> for Rc<MemoryLog> {
    type LogReader = Self;

    async fn get_log_state(&mut self) -> Result<LogState, io::Error> {
        let last_purged = self.last_purged.borrow().clone();
        let last = self
            .entries
            .borrow()
            .values()
            .next_back()
            .map(RaftEntry::log_id)
            .or_else(|| last_purged.clone());
        Ok(LogState {
            last_purged_log_id: last_purged,
            last_log_id: last,
        })
    }

    async fn save_committed(&mut self, committed: Option<LogId>) -> Result<(), io::Error> {
        *self.committed.borrow_mut() = committed;
        Ok(())
    }

    async fn read_committed(&mut self) -> Result<Option<LogId>, io::Error> {
        Ok(self.committed.borrow().clone())
    }

    async fn save_vote(&mut self, vote: &Vote) -> Result<(), io::Error> {
        *self.vote.borrow_mut() = Some(vote.clone());
        Ok(())
    }

    async fn append<I>(&mut self, entries: I, callback: IoFlushed) -> Result<(), io::Error>
    where
        I: IntoIterator<Item = Entry>,
    {
        {
            let mut log = self.entries.borrow_mut();
            for entry in entries {
                log.insert(entry.index(), entry);
            }
        }
        callback.io_completed(Ok(()));
        Ok(())
    }

    async fn truncate_after(&mut self, last_log_id: Option<LogId>) -> Result<(), io::Error> {
        let start = last_log_id.map_or(0, |log_id| log_id.index() + 1);
        drop(self.entries.borrow_mut().split_off(&start));
        Ok(())
    }

    async fn purge(&mut self, log_id: LogId) -> Result<(), io::Error> {
        let mut log = self.entries.borrow_mut();
        let kept = log.split_off(&(log_id.index() + 1));
        *log = kept;
        *self.last_purged.borrow_mut() = Some(log_id);
        Ok(())
    }

    async fn get_log_reader(&mut self) -> Self::LogReader {
        Self::clone(self)
    }
}
