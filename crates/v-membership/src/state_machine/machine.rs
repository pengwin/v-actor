use std::{cell::RefCell, io, rc::Rc};

use futures_lite::StreamExt;
use openraft::{OptionalSend, RaftSnapshotBuilder, storage::RaftStateMachine};
use tokio::sync::watch;
use v_core::cluster::Membership;

use crate::types::{
    EntryResponder, LogId, MembershipTypes, Snapshot, SnapshotData, SnapshotMeta, StoredMembership,
};

use super::MembershipState;

/// The last snapshot: what it covers and the encoded state.
#[derive(Debug, Clone)]
struct StoredSnapshot {
    meta: SnapshotMeta,
    data: Vec<u8>,
}

/// Applies the membership log and publishes every membership that changed.
#[derive(Debug)]
pub struct MembershipStateMachine {
    state: RefCell<MembershipState>,
    snapshot: RefCell<Option<StoredSnapshot>>,
    changes: watch::Sender<Membership>,
}

impl MembershipStateMachine {
    /// An empty state machine.
    pub fn new() -> Self {
        Self {
            state: RefCell::new(MembershipState::default()),
            snapshot: RefCell::new(None),
            changes: watch::Sender::new(Membership::default()),
        }
    }

    /// The membership of the current epoch.
    pub fn membership(&self) -> Membership {
        self.changes.borrow().clone()
    }

    /// Receives every membership that changed.
    pub fn subscribe(&self) -> watch::Receiver<Membership> {
        self.changes.subscribe()
    }

    fn publish(&self) {
        let membership = self.state.borrow().membership();
        self.changes.send_replace(membership);
    }
}

fn invalid(err: &dyn std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, err.to_string())
}

impl RaftSnapshotBuilder<MembershipTypes> for Rc<MembershipStateMachine> {
    type SnapshotData = SnapshotData;

    async fn build_snapshot(&mut self) -> Result<Snapshot, io::Error> {
        let (data, meta) = {
            let state = self.state.borrow();
            let data = postcard::to_allocvec(&*state).map_err(|err| invalid(&err))?;
            let meta = SnapshotMeta {
                last_log_id: state.last_applied.clone(),
                last_membership: state.raft_membership.clone(),
            };
            (data, meta)
        };
        *self.snapshot.borrow_mut() = Some(StoredSnapshot {
            meta: meta.clone(),
            data: data.clone(),
        });
        Ok(Snapshot {
            meta,
            snapshot: SnapshotData::new(data),
        })
    }
}

impl RaftStateMachine<MembershipTypes> for Rc<MembershipStateMachine> {
    type SnapshotData = SnapshotData;
    type SnapshotBuilder = Self;

    async fn applied_state(&mut self) -> Result<(Option<LogId>, StoredMembership), io::Error> {
        let state = self.state.borrow();
        Ok((state.last_applied.clone(), state.raft_membership.clone()))
    }

    async fn apply<Strm>(&mut self, mut entries: Strm) -> Result<(), io::Error>
    where
        Strm: futures_lite::Stream<Item = Result<EntryResponder, io::Error>> + Unpin + OptionalSend,
    {
        let mut changed = false;
        while let Some(next) = entries.next().await {
            let (entry, responder) = next?;
            changed |= self.state.borrow_mut().apply(&entry);
            if let Some(responder) = responder {
                responder.send(());
            }
        }
        if changed {
            self.publish();
        }
        Ok(())
    }

    async fn install_snapshot(
        &mut self,
        meta: &SnapshotMeta,
        snapshot: SnapshotData,
    ) -> Result<(), io::Error> {
        let data = snapshot.into_inner();
        let state: MembershipState = postcard::from_bytes(&data).map_err(|err| invalid(&err))?;
        *self.state.borrow_mut() = state;
        *self.snapshot.borrow_mut() = Some(StoredSnapshot {
            meta: meta.clone(),
            data,
        });
        self.publish();
        Ok(())
    }

    async fn get_current_snapshot(&mut self) -> Result<Option<Snapshot>, io::Error> {
        Ok(self.snapshot.borrow().as_ref().map(|stored| Snapshot {
            meta: stored.meta.clone(),
            snapshot: SnapshotData::new(stored.data.clone()),
        }))
    }

    async fn get_snapshot_builder(&mut self) -> Self::SnapshotBuilder {
        Self::clone(self)
    }
}
