use v_actor_derive::Message;

#[derive(Message)]
pub struct Test;

fn main() {
    use ::v_actor::message::Message;

    let name: v_actor::prelude::MessageName = Test::name();
    assert_eq!(name.to_string(), "Test".to_string());
}