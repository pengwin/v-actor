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

    fn is_terminal(&self) -> bool {
        false
    }

    fn is_ref_terminal(_: &Self::Ref) -> bool {
        false
    }
}
