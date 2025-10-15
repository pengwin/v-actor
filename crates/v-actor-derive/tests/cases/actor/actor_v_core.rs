use v_actor_derive::Actor;
use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
#[v_core]
#[id(u16)]
pub struct VirtualTest;

#[derive(Actor)]
#[virtual_actor(VirtualTest)]
#[v_core]
pub struct Test {
    id: u16,
    #[id]
    real_id: u16,
}

impl ::v_core::prelude::MessageHandler< ()> for Test {
    async fn handle(&mut self, _: ::v_core::prelude::MessageContext< ()>, _: &::v_core::prelude::ActorContext< VirtualTest>) {}
}

fn main() {
    use ::v_core::prelude::ActorWithId;

    let test = Test { id: 5, real_id: 42 };

    let id = <Test as ActorWithId<u16>>::id(&test);
    assert_eq!(id, &42);
}
