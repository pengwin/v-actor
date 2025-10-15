use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
#[id(u16)]
pub struct Test;

fn main() {
    use ::v_actor::prelude::VirtualActor;

    let id: <Test as VirtualActor>::Id = 42_u16;
    assert_eq!(id, 42_u16);
}