use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
pub struct Test {
    name: &'static str,
    bitmask: u16,
}

fn main() {
    use ::v_actor::prelude::VirtualActor;

    let name: ::v_actor::prelude::ActorName = Test::name();
    assert_eq!(name.to_string(), "Test".to_string());
}
