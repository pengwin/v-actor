use std::sync::Arc;

use v_core::{
    cluster::{ClusterError, Membership, MembershipConsensus, RaftInbox},
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
};

use super::{
    actor::ClusterActor,
    messages::{
        GetMembership, GetRaftInbox, JoinCluster, LeaveCluster, MembershipApplied, RemoveNode,
        SubscribeMembership,
    },
};

impl ClusterActor {
    fn consensus(&self) -> Result<&dyn MembershipConsensus, ClusterError> {
        self.consensus.as_deref().ok_or_else(|| {
            ClusterError::Membership("the cluster runs no consensus on membership".to_owned())
        })
    }
}

impl MessageHandler<JoinCluster> for ClusterActor {
    async fn handle(
        &mut self,
        _: MessageContext<JoinCluster>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <JoinCluster as Message>::Result {
        self.consensus()?.join().await
    }
}

impl MessageHandler<LeaveCluster> for ClusterActor {
    async fn handle(
        &mut self,
        _: MessageContext<LeaveCluster>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <LeaveCluster as Message>::Result {
        let local = self.local().clone();
        self.consensus()?.remove(local).await
    }
}

impl MessageHandler<RemoveNode> for ClusterActor {
    async fn handle(
        &mut self,
        message: MessageContext<RemoveNode>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <RemoveNode as Message>::Result {
        let RemoveNode(node) = message.message;
        self.consensus()?.remove(node).await
    }
}

impl MessageHandler<GetMembership> for ClusterActor {
    async fn handle(
        &mut self,
        _: MessageContext<GetMembership>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <GetMembership as Message>::Result {
        self.consensus.as_ref().map(|consensus| consensus.status())
    }
}

impl MessageHandler<GetRaftInbox> for ClusterActor {
    async fn handle(
        &mut self,
        _: MessageContext<GetRaftInbox>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <GetRaftInbox as Message>::Result {
        self.consensus
            .as_ref()
            .map(|consensus| consensus.inbox() as Arc<dyn RaftInbox>)
    }
}

impl MessageHandler<SubscribeMembership> for ClusterActor {
    async fn handle(
        &mut self,
        message: MessageContext<SubscribeMembership>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <SubscribeMembership as Message>::Result {
        let SubscribeMembership(listener) = message.message;
        if let Some(membership) = &self.membership {
            listener(membership.clone()).await;
        }
        self.subscribers.push(listener);
    }
}

impl MessageHandler<MembershipApplied> for ClusterActor {
    async fn handle(
        &mut self,
        message: MessageContext<MembershipApplied>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <MembershipApplied as Message>::Result {
        let MembershipApplied(membership) = message.message;
        if self
            .membership
            .as_ref()
            .is_some_and(|known| known.epoch > membership.epoch)
        {
            return;
        }
        tracing::debug!(epoch = membership.epoch, "membership changed");
        for subscriber in &self.subscribers {
            subscriber(membership.clone()).await;
        }
        self.membership = Some::<Membership>(membership);
    }
}
