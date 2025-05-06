use v_actor_derive::Message;

#[derive(Message)]
pub struct Test;

fn main() {
    use ::v_actor::message::Message;

    let id: <Test as Message>::Result = ();
    return id;
}