use shared_actors::test_actor::{
    AddStateMessage, IncrementMessage, PanicMessage, TestVirtualActor,
};

use v_actor::runtime::actors::node::{DescribeSelf, NodeVirtualActor};
use v_actor::transport::clients::reqwest_client::ReqwestClientTransport;
use v_actor::transport::{ClientTransport, RemoteActorAddr};

/// Calls the node actor and the test actor of the example server and prints the answers.
#[allow(clippy::print_stdout)]
#[tokio::main]
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let client_transport = ReqwestClientTransport::new("http://127.0.0.1:5001")?;

    let node_addr = client_transport.addr::<NodeVirtualActor>(&()).await?;

    let node_description = node_addr.send(DescribeSelf).await?;
    let node_description_pretty = serde_json::to_string_pretty(&node_description)?;

    println!("Node description '{node_description_pretty}'");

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

    println!("Response Debug [PanicMessage]: {panic:?}");
    let data = serde_json::to_string_pretty(&panic)?;
    println!("Serialized panic: {data}");

    Ok(())
}
