use std::{sync::Arc, time::Duration};

use googletest::prelude::{assert_that, eq};
use test_log::test;

use v_core::{
    actor::{Actor, DefaultActorFactory},
    prelude::{TransportRegistry, VirtualActor},
    transport::{ServerTransport, TransportEndpoint},
};
use v_runtime::{
    NodeName, VRuntimeBuilder,
    actors::node::{DescribeSelf, NodeDescription, NodeVirtualActor, RegisteredActor},
};

use crate::test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{TestActor, TestActorFactory, TestVirtualActor},
};

struct TestTransport {
    endpoints: Vec<TransportEndpoint>,
}

impl ServerTransport for TestTransport {
    fn endpoints(&self) -> &[TransportEndpoint] {
        &self.endpoints
    }

    type WithRuntime = ();

    fn with_runtime(self, _: &v_core::prelude::RuntimeRef) -> Self::WithRuntime {}
}

impl TransportRegistry for TestTransport {
    fn register_message<A, M>(&mut self)
    where
        A: VirtualActor,
        M: v_core::prelude::Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: v_core::message::FromMessage<M>,
    {
        // do nothing
    }
}

#[test(tokio::test)]
async fn should_register_node_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let endpoint: TransportEndpoint = ("test_transport", "test").into();
    let transport = TestTransport {
        endpoints: vec![endpoint.clone()],
    };
    let node_name: NodeName = "test_node".into();
    let runtime_builder = VRuntimeBuilder::default();

    // act
    let (runtime, ()) = runtime_builder
        .with_transport(transport)
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory::default())
                .register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build_with_transport(node_name.clone());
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
        actors: Arc::from(expected_actors),
        endpoints: Arc::from(vec![endpoint]),
    };
    assert_that!(&res, eq(&expected_response));

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await?;

    Ok(())
}
