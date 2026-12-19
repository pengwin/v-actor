use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};

use tokio::task::JoinHandle;
use v_core::{
    cluster::{
        ClusterConfig, ClusterError, ClusterNode, Lease, Member, Membership, MembershipConsensus,
        MembershipEvent, MembershipListener, MembershipStatus, NodeId, RaftInbox,
    },
    utils::BoxedFuture,
};

use crate::{
    network::{RaftPeers, RaftRequest},
    state_machine::MembershipStateMachine,
    types::Raft,
};

use super::{
    RaftSettings, handler::RequestHandler, inbox::ChannelInbox, lease_keeper::LeaseKeeper,
    router::Router,
};

/// The consensus on membership of the local node, through openraft.
///
/// Its tasks run on the thread it was started on: the executor thread of the cluster actor.
pub struct RaftMembership {
    local: Rc<RefCell<Member>>,
    config: Arc<ClusterConfig>,
    raft: Raft,
    router: Rc<Router>,
    inbox: Arc<ChannelInbox>,
    machine: Rc<MembershipStateMachine>,
    lease: Lease,
    listener: MembershipListener,
    tasks: RefCell<Vec<JoinHandle<()>>>,
    keeping: RefCell<bool>,
}

/// What the consensus of a node is made of, once its Raft node runs.
pub struct Parts {
    pub config: Arc<ClusterConfig>,
    pub settings: RaftSettings,
    pub raft: Raft,
    pub peers: RaftPeers,
    pub machine: Rc<MembershipStateMachine>,
    pub lease: Lease,
    pub listener: MembershipListener,
}

impl RaftMembership {
    pub(crate) fn new(parts: Parts) -> Result<Self, ClusterError> {
        let Parts {
            config,
            settings,
            raft,
            peers,
            machine,
            lease,
            listener,
        } = parts;
        let node = config
            .node(config.local())
            .cloned()
            .ok_or_else(|| ClusterError::UnknownLocalNode(config.local().clone()))?;
        let handler = Rc::new(RequestHandler::new(
            raft.clone(),
            Arc::clone(&config),
            Rc::clone(&machine),
        ));
        let router = Rc::new(Router::new(
            Arc::clone(&config),
            settings.clone(),
            raft.clone(),
            Rc::clone(&handler),
            peers,
        ));
        let (inbox, inbox_task) = ChannelInbox::start(Rc::clone(&handler));
        let mut changes = machine.subscribe();
        let notify = Arc::clone(&listener);
        let listener_task = tokio::task::spawn_local(async move {
            while changes.changed().await.is_ok() {
                let membership = changes.borrow_and_update().clone();
                notify(MembershipEvent::Changed(membership)).await;
            }
        });
        let period = config.lease().renew_interval() / 2;
        let detector_task = tokio::task::spawn_local(async move {
            loop {
                tokio::time::sleep(period).await;
                handler.detect().await;
            }
        });
        Ok(Self {
            local: Rc::new(RefCell::new(Member {
                node,
                incarnation: settings.incarnation,
            })),
            config,
            raft,
            router,
            inbox: Arc::new(inbox),
            machine,
            lease,
            listener,
            tasks: RefCell::new(vec![inbox_task, listener_task, detector_task]),
            keeping: RefCell::new(false),
        })
    }

    /// Starts the consensus with the other voters, if the local node is a voter and its log
    /// is empty; every voter does so with the same voters, so they agree.
    async fn bootstrap(&self) {
        if !self.config.is_voter(self.config.local()) {
            return;
        }
        let voters: BTreeMap<NodeId, ClusterNode> = self
            .config
            .voters()
            .iter()
            .filter_map(|id| self.config.node(id).map(|node| (id.clone(), node.clone())))
            .collect();
        if let Err(err) = self.raft.initialize(voters).await {
            tracing::debug!(%err, "membership consensus already initialized");
        }
    }

    /// Starts keeping the lease, once.
    fn keep_lease(&self) {
        if self.keeping.replace(true) {
            return;
        }
        let keeper = LeaseKeeper {
            router: Rc::clone(&self.router),
            lease: self.lease.clone(),
            settings: *self.config.lease(),
            local: Rc::clone(&self.local),
            listener: Arc::clone(&self.listener),
        };
        self.tasks
            .borrow_mut()
            .push(tokio::task::spawn_local(keeper.keep()));
    }
}

impl MembershipConsensus for RaftMembership {
    fn inbox(&self) -> Arc<dyn RaftInbox> {
        Arc::clone(&self.inbox) as Arc<dyn RaftInbox>
    }

    fn join(&self) -> BoxedFuture<'_, Result<Membership, ClusterError>> {
        Box::pin(async move {
            self.bootstrap().await;
            let member = self.local.borrow().clone();
            let (membership, sent) = self
                .router
                .change(RaftRequest::Join(member.clone()))
                .await?;
            self.lease
                .hold(member.incarnation, sent + self.config.lease().acting());
            self.keep_lease();
            Ok(membership)
        })
    }

    fn remove(&self, node: NodeId) -> BoxedFuture<'_, Result<Membership, ClusterError>> {
        Box::pin(async move {
            let (membership, _) = self.router.change(RaftRequest::Remove(node)).await?;
            Ok(membership)
        })
    }

    fn status(&self) -> MembershipStatus {
        MembershipStatus {
            leader: self.router.leader(),
            membership: self.machine.membership(),
            lease: self.lease.state(),
        }
    }

    fn shutdown(&self) -> BoxedFuture<'_, ()> {
        Box::pin(async move {
            for task in self.tasks.borrow_mut().drain(..) {
                task.abort();
            }
            if let Err(err) = self.raft.shutdown().await {
                tracing::warn!(%err, "membership consensus did not stop cleanly");
            }
        })
    }
}
