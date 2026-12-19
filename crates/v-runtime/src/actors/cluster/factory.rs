use std::sync::Arc;

use v_cluster::{ClusterConfig, MembershipListener};
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorParameters},
    runtime::RuntimeRef,
};

use super::{
    actor::ClusterActor, membership_setup::MembershipSetup, messages::MembershipNotice,
    virtual_actor::ClusterVirtualActor,
};

/// Factory of the [`ClusterActor`] of one node.
#[derive(Clone)]
pub struct ClusterActorFactory {
    config: Arc<ClusterConfig>,
    membership: Option<MembershipSetup>,
}

impl ClusterActorFactory {
    /// Creates the factory of the cluster actor of the local node of `config`.
    #[must_use]
    pub fn new(config: Arc<ClusterConfig>) -> Self {
        Self {
            config,
            membership: None,
        }
    }

    /// The factory of a cluster actor that runs the consensus on membership of `membership`.
    #[must_use]
    pub fn with_membership(mut self, membership: MembershipSetup) -> Self {
        self.membership = Some(membership);
        self
    }
}

/// Hands every event of the consensus to the cluster actor of `runtime`.
fn listener(runtime: &RuntimeRef) -> MembershipListener {
    let runtime = runtime.clone();
    Arc::new(move |event| {
        let runtime = runtime.clone();
        Box::pin(async move {
            if let Ok(cluster) = runtime.local_addr::<ClusterVirtualActor>(&()) {
                let _ = cluster.dispatch_local(MembershipNotice(event).into()).await;
            }
        })
    })
}

impl ActorFactory for ClusterActorFactory {
    type Actor = ClusterActor;

    async fn create(
        &self,
        (): (),
        runtime: &RuntimeRef,
    ) -> Result<ClusterActor, ActorFactoryError> {
        let consensus = match &self.membership {
            None => None,
            Some(setup) => Some(
                setup
                    .consensus
                    .start(
                        Arc::clone(&self.config),
                        (setup.client)(runtime),
                        setup.lease.clone(),
                        listener(runtime),
                    )
                    .await
                    .map_err(|err| ActorFactoryError::from_error(&err))?,
            ),
        };
        Ok(ClusterActor::new(Arc::clone(&self.config), consensus))
    }

    fn parameters(&self) -> ActorParameters {
        ActorParameters::default().pinned()
    }
}
