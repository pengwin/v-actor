use v_actor_derive::VirtualActor;

use super::messages::{
    CommunicateMessage, ExternalCounterMessage, GetThreadNameMessage, IncrementMessage,
    PanicMessage, SignalMessage, StopMessage, TestMessage, WaitMessage,
};

#[derive(VirtualActor)]
#[v_core]
#[message(GetThreadNameMessage)]
#[message(IncrementMessage)]
#[message(PanicMessage)]
#[message(StopMessage)]
#[message(WaitMessage)]
#[message(CommunicateMessage)]
#[message(ExternalCounterMessage)]
#[message(SignalMessage)]
#[message(TestMessage)]
#[id(u8)]
pub struct TestVirtualActor;

impl TestVirtualActor {
    pub fn id_with_error() -> u8 {
        255
    }
}
