use v_actor_derive::VirtualActor;

use super::messages::{IncrementMessage, TestMessage};

#[derive(VirtualActor)]
#[v_core]
#[id(u8)]
#[remote_message(TestMessage)]
#[remote_message(IncrementMessage)]
pub struct TestVirtualActor;
