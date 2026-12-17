use std::{sync::Arc, time::Duration};

use googletest::prelude::{assert_that, eq};
use rstest::{fixture, rstest};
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

/// Upper bound for the graceful shutdown that ends a test. Shutdown returns as soon as the
/// actors have stopped, so the bound only decides when a stuck shutdown is reported; a tight
/// one fails whenever the machine is busy.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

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

#[fixture]
fn runtime_builder() -> VRuntimeBuilder {
    VRuntimeBuilder::default()
}

#[fixture]
fn endpoint() -> TransportEndpoint {
    ("test_transport", "test").into()
}

#[fixture]
fn transport(endpoint: TransportEndpoint) -> TestTransport {
    TestTransport {
        endpoints: vec![endpoint],
    }
}

#[fixture]
fn node_name() -> NodeName {
    "test_node".into()
}

/// What the node actor reports for `node_name` with the test and default actors registered.
#[fixture]
fn expected_description(node_name: NodeName, endpoint: TransportEndpoint) -> NodeDescription {
    let actors = vec![
        RegisteredActor {
            virtual_actor_name: TestVirtualActor::name(),
            local_actor_name: TestActor::name(),
        },
        RegisteredActor {
            virtual_actor_name: DefaultVirtualActor::name(),
            local_actor_name: DefaultActor::name(),
        },
    ];
    NodeDescription {
        node_name,
        actors: Arc::from(actors),
        endpoints: Arc::from(vec![endpoint]),
    }
}

#[rstest]
#[test(tokio::test)]
async fn should_register_node_actor(
    runtime_builder: VRuntimeBuilder,
    transport: TestTransport,
    node_name: NodeName,
    #[from(expected_description)] expected_response: NodeDescription,
) -> Result<(), Box<dyn std::error::Error>> {
    // act
    let (runtime, ()) = runtime_builder
        .with_transport(transport)
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory::default())
                .register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build_transport(node_name);
    let runtime_ref = runtime.weak();

    // act
    let addr = runtime_ref.addr::<NodeVirtualActor>(&()).await?;
    let res = addr.send(DescribeSelf.into()).await?;

    // assert
    assert_that!(&res, eq(&expected_response));

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}
