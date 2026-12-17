use v_verified_core::lifecycle::InstancePhase;

use crate::{
    executor::{ExecutorHandle, ExecutorJoinHandle, ExecutorRef},
    utils::SlotHandle,
};

pub struct ExecutorEntry {
    pub handle: ExecutorHandle,
    pub _join_handle: ExecutorJoinHandle,
}

impl SlotHandle for ExecutorEntry {
    type Ref = ExecutorRef;

    fn to_ref(&self) -> Self::Ref {
        self.handle.weak()
    }

    fn phase(&self) -> InstancePhase {
        InstancePhase::Live
    }

    fn ref_phase(_: &Self::Ref) -> InstancePhase {
        InstancePhase::Live
    }

    fn stop(&self) {}

    async fn released(&self) -> bool {
        true
    }
}
