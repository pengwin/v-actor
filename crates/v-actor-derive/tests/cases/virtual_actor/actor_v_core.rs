use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
#[v_core]
#[id(u16)]
pub struct Test;

fn main() {
    use ::v_core::prelude::VirtualActor;

    let id: <Test as VirtualActor>::Id = 42_u16;
    assert_eq!(id, 42_u16);
}