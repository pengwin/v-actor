#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

#[path = "test_actors/mod.rs"]
mod test_actors;

use std::{sync::Arc, time::Duration, vec};

use googletest::prelude::{assert_that, container_eq, eq};
use rstest::{fixture, rstest};
use test_log::test;

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    remote_actor::{CalculateMessage, RemoteActorFactory, RemoteVirtualActor, SetStateMessage},
    test_actor::{IncrementMessage, SendRemoteMessage, TestActorFactory, TestVirtualActor},
};

use v_axum_transport::{client::AxumClientTransport, server::VTransportRouterExt};

use v_core::{actor::DefaultActorFactory, placement::RemoteOnlyPlacementStrategy};
use v_core::{
    placement::{ActorPlacementStrategy, RoundRobbinPlacement},
    transport::{ClientTransport, RemoteActorAddr},
};
use v_runtime::{
    VRuntime, VRuntimeBuilder,
    actors::node::{DescribeSelf, NodeVirtualActor},
};

/// Upper bound for the graceful shutdown that ends a test. Shutdown returns as soon as the
/// actors have stopped, so the bound only decides when a stuck shutdown is reported; a tight
/// one fails whenever the machine is busy.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

const NUM_NODES: usize = 10;

struct Node {
    runtime: VRuntime,
    transport: AxumClientTransport,
}

struct LinkedNodes {
    local_runtime: VRuntime,
    remote_runtime: VRuntime,
    remote: Arc<AxumClientTransport>,
}

struct RoundRobbinNodes {
    local_runtime: VRuntime,
    remote_runtimes: Vec<VRuntime>,
}

/// A node hosting the test actor and the default actor.
#[fixture]
fn node() -> Node {
    let (runtime, router) = VRuntimeBuilder::default()
        .with_transport(axum::Router::new().into_axum_transport("127.0.0.1"))
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build_transport("test_node");

    Node {
        runtime,
        transport: AxumClientTransport::new(router),
    }
}

/// A node hosting only the remote actor.
#[fixture]
fn remote_node() -> Node {
    let (runtime, router) = VRuntimeBuilder::default()
        .with_transport(axum::Router::new().into_axum_transport("127.0.0.1"))
        .with_executor("test_executor", |builder| {
            builder.register_without_placement(RemoteActorFactory)
        })
        .build_transport("test_node");

    Node {
        runtime,
        transport: AxumClientTransport::new(router),
    }
}

/// A local node which places the remote actor on one remote node.
#[fixture]
fn linked_nodes(remote_node: Node) -> LinkedNodes {
    let remote = Arc::new(remote_node.transport);
    let remote_only_strategy = RemoteOnlyPlacementStrategy::new(remote.clone());
    let (local_runtime, _) = VRuntimeBuilder::default()
        .with_transport(axum::Router::new().into_axum_transport("127.0.0.1"))
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<DefaultActor>::default())
                .register_with_placement(RemoteActorFactory, remote_only_strategy)
        })
        .build_transport("test_node");

    LinkedNodes {
        local_runtime,
        remote_runtime: remote_node.runtime,
        remote,
    }
}

/// A local node which places the remote actor round-robin on `NUM_NODES` remote nodes.
#[fixture]
fn round_robbin_nodes() -> RoundRobbinNodes {
    let mut remote_runtimes = Vec::new();
    let mut remotes: Vec<Arc<dyn ActorPlacementStrategy<RemoteVirtualActor>>> = Vec::new();
    for _ in 0..NUM_NODES {
        let remote = remote_node();
        remote_runtimes.push(remote.runtime);
        remotes.push(Arc::new(RemoteOnlyPlacementStrategy::new(Arc::new(
            remote.transport,
        ))));
    }
    let round_robbin = RoundRobbinPlacement::new(remotes);
    let (local_runtime, _) = VRuntimeBuilder::default()
        .with_transport(axum::Router::new().into_axum_transport("127.0.0.1"))
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<DefaultActor>::default())
                .register_with_placement(RemoteActorFactory, round_robbin)
        })
        .build_transport("test_node");

    RoundRobbinNodes {
        local_runtime,
        remote_runtimes,
    }
}

#[rstest]
#[test(tokio::test)]
async fn should_register_actor(node: Node) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let Node { runtime, transport } = node;
    let runtime_ref = runtime.weak();

    let local_addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;

    local_addr.dispatch_local(IncrementMessage.into()).await?;
    local_addr.dispatch_local(IncrementMessage.into()).await?;

    // act
    let addr = transport.addr::<TestVirtualActor>(&42).await?;
    addr.dispatch(IncrementMessage).await?;
    let response = addr.send(IncrementMessage).await?;

    // send message to default actor
    let addr = transport.addr::<DefaultVirtualActor>(&()).await?;
    addr.send(()).await?;

    // assert
    assert_that!(response, eq(4));

    // cleanup
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_register_node_actor(node: Node) -> Result<(), Box<dyn std::error::Error>> {
    // act
    let addr = node.transport.addr::<NodeVirtualActor>(&()).await?;
    let response = addr.send(DescribeSelf).await?;

    // assert
    assert_that!(&response.node_name, eq(&"test_node".into()));

    // cleanup
    node.runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_send_remote_message(
    linked_nodes: LinkedNodes,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let local_ctx = linked_nodes.local_runtime.weak();

    let local_addr = local_ctx.local_addr::<TestVirtualActor>(&42)?;

    let remote_addr = linked_nodes.remote.addr::<RemoteVirtualActor>(&42).await?;
    remote_addr.dispatch(SetStateMessage { value: 5 }).await?;

    // act
    let res = local_addr
        .send_local(SendRemoteMessage { value: 42 }.into())
        .await??;

    // assert
    assert_that!(res, eq(42 * 5));

    // cleanup
    linked_nodes
        .local_runtime
        .shutdown(SHUTDOWN_TIMEOUT)
        .await?;
    linked_nodes
        .remote_runtime
        .shutdown(SHUTDOWN_TIMEOUT)
        .await?;

    Ok(())
}

#[rstest]
#[test(tokio::test)]
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::needless_range_loop)]
async fn should_send_round_robbin(
    round_robbin_nodes: RoundRobbinNodes,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let RoundRobbinNodes {
        local_runtime,
        remote_runtimes: runtimes,
    } = round_robbin_nodes;

    // set state for actors on all remote nodes
    for i in 0..NUM_NODES {
        let id = i as u8;
        let ctx = runtimes[i].weak();
        let local_addr = ctx.local_addr::<RemoteVirtualActor>(&id)?;
        local_addr
            .dispatch_local(SetStateMessage { value: id }.into())
            .await?;
    }

    // act
    // update state of remote actors
    for i in 0..NUM_NODES {
        let id = i as u8;
        let ctx = local_runtime.weak();
        let local_addr = ctx.local_addr::<TestVirtualActor>(&id)?;
        local_addr
            .send_local(SendRemoteMessage { value: id }.into())
            .await??;
    }

    // assert

    let mut results = Vec::new();
    // collect state of actors
    for i in 0..NUM_NODES {
        let id = i as u8;
        let ctx = runtimes[i].weak();
        let local_addr = ctx.local_addr::<RemoteVirtualActor>(&id)?;
        let result = local_addr
            .send_local(CalculateMessage { value: 1 }.into())
            .await?;
        results.push(result);
    }

    let expected = vec![0, 1, 4, 9, 16, 25, 36, 49, 64, 81];
    assert_that!(results, container_eq(expected));

    // cleanup
    local_runtime.shutdown(SHUTDOWN_TIMEOUT).await?;
    for runtime in runtimes {
        runtime.shutdown(SHUTDOWN_TIMEOUT).await?;
    }

    Ok(())
}
