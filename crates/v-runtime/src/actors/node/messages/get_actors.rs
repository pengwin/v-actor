use serde::{Deserialize, Serialize};
use v_actor_derive::Message;

use super::super::actor_names_collections::RegisteredActor;

/// Message to garbage collect actors.
#[derive(Message, Serialize, Deserialize)]
#[v_core]
#[result(Vec<RegisteredActor>)]
pub struct GetActorsMessage;
