use std::{cell::RefCell, rc::Rc, time::Instant};

use v_core::cluster::{Lease, LeaseSettings, Member, MembershipEvent, MembershipListener};

use crate::network::{ChangeError, RaftRequest};

use super::{RaftSettings, router::Router};

/// Keeps the lease of the local node: renews it with the leader, fences the node when the
/// lease runs out or the leader no longer knows its incarnation, and rejoins as a new
/// incarnation after that.
pub struct LeaseKeeper {
    pub router: Rc<Router>,
    pub lease: Lease,
    pub settings: LeaseSettings,
    pub local: Rc<RefCell<Member>>,
    pub listener: MembershipListener,
}

impl LeaseKeeper {
    /// Runs until the consensus stops.
    pub async fn keep(self) {
        loop {
            let Some(deadline) = self.lease.deadline() else {
                self.rejoin().await;
                continue;
            };
            let sent = Instant::now();
            if sent >= deadline {
                self.fence().await;
                continue;
            }
            let member = self.local.borrow().clone();
            let wait = self.settings.renew_interval().min(deadline - sent);
            match tokio::time::timeout(wait, self.router.renew(&member)).await {
                Ok(Ok(())) => self
                    .lease
                    .hold(member.incarnation, sent + self.settings.acting()),
                Ok(Err(ChangeError::NotMember)) => {
                    tracing::warn!(incarnation = member.incarnation, "no longer a member");
                    self.fence().await;
                    continue;
                }
                Ok(Err(err)) => tracing::debug!(?err, "lease not renewed"),
                Err(_) => tracing::debug!("lease renewal timed out"),
            }
            let next = sent + self.settings.renew_interval();
            let until = self
                .lease
                .deadline()
                .map_or(next, |deadline| deadline.min(next));
            tokio::time::sleep_until(until.into()).await;
        }
    }

    /// Fences the node: it stops acting before the leader may remove it.
    async fn fence(&self) {
        if let Some(incarnation) = self.lease.fence() {
            tracing::warn!(incarnation, "lease lost: the node fenced itself");
            (self.listener)(MembershipEvent::Fenced { incarnation }).await;
        }
    }

    /// Joins again as a new incarnation, until it succeeds.
    async fn rejoin(&self) {
        // Nothing the node ran as the fenced incarnation may overlap with what it runs as the
        // next one: it joins again only once every instance it stopped has ended.
        self.lease.drained().await;
        let member = {
            let mut local = self.local.borrow_mut();
            local.incarnation = (local.incarnation + 1).max(RaftSettings::clock_incarnation());
            local.clone()
        };
        loop {
            match self.router.change(RaftRequest::Join(member.clone())).await {
                Ok((_, sent)) => {
                    self.lease
                        .hold(member.incarnation, sent + self.settings.acting());
                    tracing::info!(incarnation = member.incarnation, "rejoined");
                    (self.listener)(MembershipEvent::Rejoined(member)).await;
                    return;
                }
                Err(err) => {
                    tracing::debug!(%err, "rejoin failed");
                    tokio::time::sleep(self.settings.renew_interval()).await;
                }
            }
        }
    }
}
