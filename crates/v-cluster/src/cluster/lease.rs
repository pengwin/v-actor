use std::{sync::Arc, time::Instant};

use parking_lot::Mutex;

use v_core::utils::BoxedSendFuture;

/// Whether the local node may act as a member of the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LeaseState {
    /// The node has not joined yet.
    Unheld,
    /// The node holds the lease of its incarnation, until its deadline.
    Held {
        /// The incarnation that holds the lease.
        incarnation: u64,
    },
    /// The node could not renew in time, or was removed: it stopped acting, and rejoins as a new
    /// incarnation.
    Fenced {
        /// The incarnation that lost its lease.
        incarnation: u64,
    },
}

/// Called when the local node fences itself.
pub type FenceHook = Box<dyn Fn() + Send + Sync>;

/// Gives a future that completes once what a fenced node stopped has ended.
pub type DrainHook = Box<dyn Fn() -> BoxedSendFuture<'static, ()> + Send + Sync>;

struct LeaseCell {
    state: LeaseState,
    deadline: Option<Instant>,
}

struct LeaseInner {
    cell: Mutex<LeaseCell>,
    hooks: Mutex<Vec<FenceHook>>,
    drains: Mutex<Vec<DrainHook>>,
}

/// The lease of the local node, shared by the consensus that renews it and by everything that
/// must stop acting without it, such as the directories.
///
/// Check [`Lease::is_held`] before every effect taken as a member: it compares the deadline
/// with the monotonic clock, so it turns false at the deadline even before the consensus
/// noticed and fenced the node.
#[derive(Clone)]
pub struct Lease {
    inner: Arc<LeaseInner>,
}

impl Lease {
    /// A lease that is not held yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(LeaseInner {
                cell: Mutex::new(LeaseCell {
                    state: LeaseState::Unheld,
                    deadline: None,
                }),
                hooks: Mutex::new(Vec::new()),
                drains: Mutex::new(Vec::new()),
            }),
        }
    }

    /// The state of the lease.
    #[must_use]
    pub fn state(&self) -> LeaseState {
        self.inner.cell.lock().state
    }

    /// Until when the node acts, while it holds the lease.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        let cell = self.inner.cell.lock();
        match cell.state {
            LeaseState::Held { .. } => cell.deadline,
            LeaseState::Unheld | LeaseState::Fenced { .. } => None,
        }
    }

    /// Whether the node may act now.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.is_held_at(Instant::now())
    }

    /// Whether the node may act at `now`.
    #[must_use]
    pub fn is_held_at(&self, now: Instant) -> bool {
        self.deadline().is_some_and(|deadline| now < deadline)
    }

    /// Records that `incarnation` holds the lease until `deadline`; a deadline earlier than
    /// the one held already does not shorten it.
    pub fn hold(&self, incarnation: u64, deadline: Instant) {
        let mut cell = self.inner.cell.lock();
        let extends =
            matches!(cell.state, LeaseState::Held { incarnation: held } if held == incarnation);
        cell.deadline = Some(match cell.deadline {
            Some(current) if extends => current.max(deadline),
            _ => deadline,
        });
        cell.state = LeaseState::Held { incarnation };
    }

    /// Fences the node: it stops acting, and every hook runs. Returns the incarnation that was
    /// fenced, or `None` when the lease was not held.
    #[must_use = "the incarnation tells whether this call fenced the node"]
    pub fn fence(&self) -> Option<u64> {
        let incarnation = {
            let mut cell = self.inner.cell.lock();
            let LeaseState::Held { incarnation } = cell.state else {
                return None;
            };
            cell.state = LeaseState::Fenced { incarnation };
            cell.deadline = None;
            incarnation
        };
        for hook in self.inner.hooks.lock().iter() {
            hook();
        }
        Some(incarnation)
    }

    /// Runs `hook` every time the node fences itself.
    pub fn on_fence(&self, hook: FenceHook) {
        self.inner.hooks.lock().push(hook);
    }

    /// Makes [`Lease::drained`] wait for the future `hook` gives.
    pub fn on_drain(&self, hook: DrainHook) {
        self.inner.drains.lock().push(hook);
    }

    /// Completes once everything the node stopped when it fenced itself has ended, such as the
    /// instances of its directories: a fenced node rejoins only after that.
    pub async fn drained(&self) {
        let pending: Vec<BoxedSendFuture<'static, ()>> =
            self.inner.drains.lock().iter().map(|hook| hook()).collect();
        for drain in pending {
            drain.await;
        }
    }
}

impl Default for Lease {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Lease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cell = self.inner.cell.lock();
        f.debug_struct("Lease")
            .field("state", &cell.state)
            .field("deadline", &cell.deadline)
            .finish_non_exhaustive()
    }
}
