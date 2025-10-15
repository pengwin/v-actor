#![allow(missing_docs)]

use shared_actors::test_actor::{
    AddStateMessage, IncrementMessage, PanicMessage, TestVirtualActor,
};

use v_actor::runtime::actors::node::{GetActorsMessage, NodeVirtualActor};
use v_actor::transport::clients::reqwest_client::ReqwestClientTransport;
use v_actor::transport::{ClientTransport, RemoteActorAddr};

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client_transport = ReqwestClientTransport::new("http://127.0.0.1:5001")?;

    let node_addr = client_transport
        .addr::<NodeVirtualActor>(&"test_node".into())
        .await?;

    let actors = node_addr.send(GetActorsMessage).await?;

    println!("Actors on node 'test_node':");
    for actor in actors {
        println!("{} - {}", actor.virtual_actor_name, actor.local_actor_name);
    }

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
