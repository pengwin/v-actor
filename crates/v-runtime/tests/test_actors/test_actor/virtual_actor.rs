use v_actor_derive::VirtualActor;

use super::messages::{IncrementMessage, TestMessage};

#[derive(VirtualActor)]
#[v_core]
#[id(u8)]
#[message(TestMessage)]
#[message(IncrementMessage)]
pub struct TestVirtualActor;
