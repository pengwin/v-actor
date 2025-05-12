#![allow(missing_docs)]

#[path = "test_actors/mod.rs"]
mod test_actors;

use std::{sync::Arc, time::Duration, vec};

use axum::Router;

use googletest::prelude::{assert_that, container_eq, eq};
use test_log::test;

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    remote_actor::{CalculateMessage, RemoteActorFactory, RemoteVirtualActor, SetStateMessage},
    test_actor::{IncrementMessage, SendRemoteMessage, TestActorFactory, TestVirtualActor},
};

use v_axum_transport::{
    client::AxumClientTransport,
    server::{TransportState, VTransportRouterExt, VTransportRouterStateExt},
};

use v_core::{actor::DefaultActorFactory, placement::RemoteOnlyPlacementStrategy};
use v_core::{
    placement::{ActorPlacementStrategy, RoundRobbinPlacement},
    transport::{ClientTransport, RemoteActorAddr},
};
use v_runtime::{ActorRegistryBuilder, VRuntime};
use v_tokio_runtime::TokioRuntime;

#[test(tokio::test)]
async fn should_register_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let (runtime, transport) = create_axum_node(
        |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
        },
        |router| {
            router
                .expose_actor::<TestVirtualActor>()
                .expose_actor::<DefaultVirtualActor>()
        },
    );

    let local_addr = runtime.local_addr::<TestVirtualActor>(&42)?;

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
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

#[test(tokio::test)]
#[allow(clippy::redundant_closure_for_method_calls)]
async fn should_send_remote_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange

    //setup remote node
    let (remote_runtime, remote) = create_axum_node(
        |builder| builder.register_without_placement(RemoteActorFactory),
        |router| router.expose_actor::<RemoteVirtualActor>(),
    );

    let remote = Arc::new(remote);

    let remote_only_strategy = RemoteOnlyPlacementStrategy::new(remote.clone());

    let (local_runtime, _) = create_axum_node(
        |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
                .register_with_placement(RemoteActorFactory, remote_only_strategy)
        },
        |router| router,
    );

    let local_addr = local_runtime.local_addr::<TestVirtualActor>(&42)?;

    let remote_addr = remote.addr::<RemoteVirtualActor>(&42).await?;
    remote_addr.dispatch(SetStateMessage { value: 5 }).await?;

    // act
    let res = local_addr
        .send_local(SendRemoteMessage { value: 42 }.into())
        .await??;

    // assert
    assert_that!(res, eq(42 * 5));

    // cleanup
    local_runtime.shutdown(Duration::from_millis(1)).await;
    remote_runtime.shutdown(Duration::from_millis(1)).await;

    Ok(())
}

#[test(tokio::test)]
#[allow(clippy::redundant_closure_for_method_calls)]
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::needless_range_loop)]
async fn should_send_round_robbin() -> Result<(), Box<dyn std::error::Error>> {
    // arrange

    //setup remote nodes
    const NUM_NODES: usize = 10;
    let mut runtimes = Vec::new();
    let mut remotes: Vec<Arc<dyn ActorPlacementStrategy<TokioRuntime, RemoteVirtualActor>>> =
        Vec::new();

    for _ in 0..NUM_NODES {
        let (remote_runtime, remote) = create_axum_node(
            |builder| builder.register_without_placement(RemoteActorFactory),
            |router| router.expose_actor::<RemoteVirtualActor>(),
        );
        runtimes.push(remote_runtime);
        remotes.push(Arc::new(RemoteOnlyPlacementStrategy::new(Arc::new(remote))));
    }

    let round_robbin = RoundRobbinPlacement::new(remotes);

    let (local_runtime, _) = create_axum_node(
        |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
                .register_with_placement(RemoteActorFactory, round_robbin)
        },
        |router| router,
    );

    // set state for actors on all remote nodes
    for i in 0..NUM_NODES {
        let id = i as u8;
        let local_addr = runtimes[i].local_addr::<RemoteVirtualActor>(&id)?;
        local_addr
            .dispatch_local(SetStateMessage { value: id }.into())
            .await?;
    }

    // act
    // update state of remote actors
    for i in 0..NUM_NODES {
        let id = i as u8;
        let local_addr = local_runtime.local_addr::<TestVirtualActor>(&id)?;
        local_addr
            .send_local(SendRemoteMessage { value: id }.into())
            .await??;
    }

    // assert

    let mut results = Vec::new();
    // collect state of actors
    for i in 0..NUM_NODES {
        let id = i as u8;
        let local_addr = runtimes[i].local_addr::<RemoteVirtualActor>(&id)?;
        let result = local_addr
            .send_local(CalculateMessage { value: 1 }.into())
            .await?;
        results.push(result);
    }

    let expected = vec![0, 1, 4, 9, 16, 25, 36, 49, 64, 81];
    assert_that!(results, container_eq(expected));

    // cleanup
    local_runtime.shutdown(Duration::from_millis(1)).await;
    for runtime in runtimes {
        runtime.shutdown(Duration::from_millis(1)).await;
    }

    Ok(())
}

fn create_axum_node<A, R>(
    actors_configurator: A,
    remotes_configurator: R,
) -> (VRuntime<TokioRuntime>, AxumClientTransport<TokioRuntime>)
where
    A: FnOnce(ActorRegistryBuilder<TokioRuntime>) -> ActorRegistryBuilder<TokioRuntime>,
    R: FnOnce(
        axum::Router<TransportState<TokioRuntime>>,
    ) -> axum::Router<TransportState<TokioRuntime>>,
{
    let runtime = v_runtime::VRuntimeBuilder::<v_tokio_runtime::TokioRuntime>::default()
        .with_executor("test_executor", actors_configurator)
        .build("test_node");

    let router = Router::new();
    let router = remotes_configurator(router);
    let router = router.with_runtime(&runtime);

    let transport = AxumClientTransport::<TokioRuntime>::new(router);
    (runtime, transport)
}
