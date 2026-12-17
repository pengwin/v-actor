use v_actor::prelude::Message;

/// The cheapest useful message: the actor counts it and replies with the count.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[result(u64)]
pub struct Touch;
