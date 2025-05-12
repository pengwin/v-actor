#![allow(missing_docs)]
#![allow(clippy::multiple_crate_versions)]

use shared_actors::test_actor::{
    AddStateMessage, IncrementMessage, PanicMessage, TestVirtualActor,
};
use v_actor::async_runtime::TokioRuntime;
use v_actor::transport::clients::reqwest_client::ReqwestClientTransport;
use v_actor::transport::{ClientTransport, RemoteActorAddr};

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client_transport = ReqwestClientTransport::<TokioRuntime>::new("http://127.0.0.1:5001")?;

    let addr = client_transport
        .addr::<TestVirtualActor>(&"TestActor: 42".to_string())
        .await?;

    addr.dispatch(IncrementMessage).await?;

    let res = addr.send(AddStateMessage { value: 10 }).await?;

    println!("Response [AddStateMessage]: {res}");

    let panic = addr
        .send(PanicMessage {
            message: "Panic test".to_string(),
        })
        .await;

    println!("Response [PanicMessage]: {panic:?}");

    Ok(())
}
