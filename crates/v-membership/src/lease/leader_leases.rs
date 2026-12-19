use std::{collections::HashMap, time::Instant};

use v_core::cluster::{LeaseSettings, NodeId};

/// The leases of the members, as the leader sees them: when it last granted a renewal to each.
///
/// They are kept in memory on the leader only. A leader that takes over knows no earlier
/// renewal, so it counts every lease as renewed when it took over: it never removes a member
/// earlier than a full lease and the drift after that. A renewal is granted only after the
/// leader confirmed it still leads, so any lease a deposed leader granted was asked for before
/// its successor took over, and ends before the successor may remove the node.
#[derive(Debug, Clone)]
pub struct LeaderLeases {
    settings: LeaseSettings,
    term: Option<u64>,
    since: Option<Instant>,
    renewed: HashMap<NodeId, Instant>,
}

impl LeaderLeases {
    /// No leadership and no leases yet.
    #[must_use]
    pub fn new(settings: LeaseSettings) -> Self {
        Self {
            settings,
            term: None,
            since: None,
            renewed: HashMap::new(),
        }
    }

    /// The local node leads in `term` at `now`. In a term it did not lead before, every lease
    /// starts again at `now`.
    pub fn lead(&mut self, term: u64, now: Instant) {
        if self.term != Some(term) {
            self.term = Some(term);
            self.since = Some(now);
            self.renewed.clear();
        }
    }

    /// The local node does not lead.
    pub fn follow(&mut self) {
        self.term = None;
        self.since = None;
        self.renewed.clear();
    }

    /// The leader granted a renewal of `node` at `now`.
    pub fn renewed(&mut self, node: NodeId, now: Instant) {
        let entry = self.renewed.entry(node).or_insert(now);
        *entry = (*entry).max(now);
    }

    /// The leader removed `node`.
    pub fn forget(&mut self, node: &NodeId) {
        self.renewed.remove(node);
    }

    /// Until when the leader keeps `node`, while it leads.
    #[must_use]
    pub fn removable_from(&self, node: &NodeId) -> Option<Instant> {
        let since = self.since?;
        let last = self
            .renewed
            .get(node)
            .map_or(since, |renewed| since.max(*renewed));
        Some(last + self.settings.removal_after())
    }

    /// The members of `members` whose lease and drift passed at `now`, while the local node
    /// leads; none otherwise.
    pub fn expired<'a>(
        &self,
        members: impl IntoIterator<Item = &'a NodeId>,
        now: Instant,
    ) -> Vec<NodeId> {
        members
            .into_iter()
            .filter(|node| self.removable_from(node).is_some_and(|from| now >= from))
            .cloned()
            .collect()
    }
}
