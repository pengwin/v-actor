use v_actor_derive::VirtualActor;

use super::messages::{IncrementMessage, SendRemoteMessage, TestMessage};

#[derive(VirtualActor)]
#[id(u8)]
#[v_core]
#[remote_message(TestMessage)]
#[remote_message(IncrementMessage)]
#[remote_message(SendRemoteMessage)]
pub struct TestVirtualActor;
