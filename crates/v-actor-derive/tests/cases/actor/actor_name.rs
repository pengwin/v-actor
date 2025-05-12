use v_actor_derive::VirtualActor;
use v_actor_derive::Actor;

#[derive(VirtualActor)]
pub struct VirtualTest;

#[derive(Actor)]
#[virtual_actor(VirtualTest)]
pub struct Test;

impl<R: ::v_actor::prelude::AsyncRuntime> ::v_actor::prelude::MessageHandler<R, ()> for Test {
    async fn handle(&mut self, _: ::v_actor::prelude::MessageContext<R, ()>, _: &::v_actor::prelude::ActorContext<R, VirtualTest>) {
        
    }
}

fn main() {
    use ::v_actor::prelude::Actor;
    use ::v_actor::async_runtime::TokioRuntime;

    let name: ::v_actor::prelude::ActorName = <Test as Actor<TokioRuntime>>::name();
    assert_eq!(name.to_string(), "Test".to_string());
}
