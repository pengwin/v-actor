use v_actor_derive::Message;

#[derive(Message)]
#[v_core]
#[result(Result<u16, String>)]
pub struct Test;

fn main() {
    use ::v_core::message::Message;

    let ok_res: <Test as Message>::Result = Ok(42_u16);
    let err_res: <Test as Message>::Result = Err("error".to_string());
    
    assert_eq!(ok_res, Ok(42_u16));
    assert_eq!(err_res, Err("error".to_string()));
}