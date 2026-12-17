use std::sync::Arc;

use v_actor_derive::Actor;
use v_core::{
    context::{ActorContext, MessageContext},
    message::MessageHandler,
};

use super::{InstanceNumberMessage, Probe, ProbeVirtualActor, StopAndHoldMessage};

#[derive(Actor)]
#[v_core]
#[virtual_actor(ProbeVirtualActor)]
pub struct ProbeActor {
    id: u8,
    probe: Arc<Probe>,
    number: usize,
}

impl ProbeActor {
    pub fn new(id: u8, probe: Arc<Probe>) -> Self {
        let number = probe.on_constructed();
        Self { id, probe, number }
    }
}

impl Drop for ProbeActor {
    fn drop(&mut self) {
        self.probe.on_dropped();
    }
}

impl MessageHandler<InstanceNumberMessage> for ProbeActor {
    async fn handle(
        &mut self,
        _: MessageContext<InstanceNumberMessage>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> usize {
        self.number
    }
}

impl MessageHandler<StopAndHoldMessage> for ProbeActor {
    async fn handle(
        &mut self,
        _: MessageContext<StopAndHoldMessage>,
        ctx: &ActorContext<Self::VirtualActor>,
    ) {
        ctx.stop();
        self.probe.holding.notify_one();
        self.probe.hold_gate.notified().await;
    }
}
