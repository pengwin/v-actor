use std::sync::{Arc, atomic::Ordering};

use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    runtime::RuntimeRef,
};

use super::{Probe, ProbeActor};

/// Creates probe actors; a slow factory waits for the create gate of its probe first.
#[derive(Clone)]
pub struct ProbeActorFactory {
    pub probe: Arc<Probe>,
    pub slow: bool,
}

impl ActorFactory for ProbeActorFactory {
    type Actor = ProbeActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &RuntimeRef,
    ) -> Result<Self::Actor, ActorFactoryError> {
        self.probe.factory_calls.fetch_add(1, Ordering::SeqCst);
        self.probe.creating.notify_one();
        if self.slow {
            self.probe.create_gate.notified().await;
        }
        Ok(ProbeActor::new(id, Arc::clone(&self.probe)))
    }
}
