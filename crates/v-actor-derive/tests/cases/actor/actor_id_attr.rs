use v_actor_derive::Actor;
use v_actor_derive::VirtualActor;

#[derive(VirtualActor)]
#[id(u16)]
pub struct VirtualTest;

#[derive(Actor)]
#[virtual_actor(VirtualTest)]
pub struct Test {
    id: u16,
    #[id]
    real_id: u16,
}

impl ::v_actor::prelude::MessageHandler< ()> for Test {
    async fn handle(&mut self, _: ::v_actor::prelude::MessageContext< ()>, _: &::v_actor::prelude::ActorContext< VirtualTest>) {}
}

fn main() {
    use ::v_actor::async_runtime::TokioRuntime;
    use ::v_actor::prelude::ActorWithId;

    let test = Test { id: 5, real_id: 42 };

    let id = <Test as ActorWithId<TokioRuntime, u16>>::id(&test);
    assert_eq!(id, &42);
}
