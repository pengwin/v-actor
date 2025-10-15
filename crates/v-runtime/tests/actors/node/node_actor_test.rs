use std::time::Duration;

use googletest::prelude::{assert_that, eq};
use test_log::test;

use v_core::{
    actor::{Actor, DefaultActorFactory},
    prelude::VirtualActor,
    transport::TransportEndpoint,
};
use v_runtime::{
    NodeName, VRuntimeBuilder,
    actors::node::{DescribeSelf, NodeDescription, NodeVirtualActor, RegisteredActor},
};

use crate::test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{TestActor, TestActorFactory, TestVirtualActor},
};

#[test(tokio::test)]
async fn should_register_node_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let node_name: NodeName = "test_node".into();
    let runtime_builder = VRuntimeBuilder::default();
    let endpoint: TransportEndpoint = ("test_transport", "test").into();

    // act
    let runtime = runtime_builder
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory::default())
                .register(DefaultActorFactory::<DefaultActor>::default())
        })
        .add_transport(endpoint.clone())
        .build(node_name.clone());
    let runtime_ref = runtime.weak();

    // act
    let addr = runtime_ref.addr::<NodeVirtualActor>(&()).await?;
    let res = addr.send(DescribeSelf.into()).await?;

    // assert
    let expected_actors = vec![
        RegisteredActor {
            virtual_actor_name: TestVirtualActor::name(),
            local_actor_name: TestActor::name(),
        },
        RegisteredActor {
            virtual_actor_name: DefaultVirtualActor::name(),
            local_actor_name: DefaultActor::name(),
        },
    ];
    let expected_response = NodeDescription {
        node_name: node_name.clone(),
        actors: expected_actors,
        endpoints: vec![endpoint],
    };
    assert_that!(&res, eq(&expected_response));

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await?;

    Ok(())
}
