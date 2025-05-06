use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
pub struct Test;

fn main() {
    use ::v_actor::prelude::VirtualActor;

    let id: <Test as VirtualActor>::Id = ();
    return id;
}