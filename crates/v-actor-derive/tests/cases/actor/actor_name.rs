use v_actor_derive::VirtualActor;
use v_actor_derive::Actor;

#[derive(VirtualActor)]
pub struct VirtualTest;

#[derive(Actor)]
#[virtual_actor(VirtualTest)]
pub struct Test;

impl ::v_actor::prelude::MessageHandler< ()> for Test {
    async fn handle(&mut self, _: ::v_actor::prelude::MessageContext< ()>, _: &::v_actor::prelude::ActorContext< VirtualTest>) {
        
    }
}

fn main() {
    use ::v_actor::prelude::Actor;
    use ::v_actor::async_runtime::TokioRuntime;

    let name: ::v_actor::prelude::ActorName = <Test as Actor<TokioRuntime>>::name();
    assert_eq!(name.to_string(), "Test".to_string());
}
