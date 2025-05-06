use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
pub struct Test {
    id: u16
}

fn main() {
    use ::v_actor::prelude::VirtualActor;

    let id: <Test as VirtualActor>::Id = 42_u16;
    assert_eq!(id, 42_u16);
}