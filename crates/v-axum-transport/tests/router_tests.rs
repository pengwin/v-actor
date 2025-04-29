#![allow(missing_docs)]

#[path = "test_actors/mod.rs"]
mod test_actors;

use axum::{
    Router,
    body::Body,
    http::{self, Request},
    routing::RouterIntoService,
};

use http_body_util::BodyExt;

use googletest::prelude::{assert_that, eq};

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{IncrementMessage, TestActorFactory, TestVirtualActor},
};
use v_async_runtime::AsyncRuntime;
use v_axum_transport::{
    ActorMessageDto, ActorResponseDto, ActorRuntimeError, VTransportRouterExt, VTransportRouterStateExt
};

use tower::{Service, ServiceExt};
use v_core::{
    actor::DefaultActorFactory,
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};
use v_tokio_runtime::TokioRuntime;

#[tokio::test]
async fn should_register_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime = v_runtime::VRuntimeBuilder::<v_tokio_runtime::TokioRuntime>::default()
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
        })
        .build();

    let local_addr = runtime
        .addr::<TestVirtualActor>(&42)?;

    local_addr.dispatch_local(IncrementMessage).await?;
    local_addr.dispatch_local(IncrementMessage).await?;


    // act
    let mut app = Router::new()
        .expose_actor::<TestVirtualActor>()
        .expose_actor::<DefaultVirtualActor>()
        .with_runtime(&runtime)
        .into_service();

    let test_actor_response = send_msg::<TokioRuntime, TestVirtualActor, _>(&mut app, 42, IncrementMessage).await??;
    send_msg::<TokioRuntime, DefaultVirtualActor, _>(&mut app, (),  ()).await??;

    // assert
    assert_that!(test_actor_response, eq(3));

    // cleanup
    runtime.shutdown().await;
    drop(runtime);

    Ok(())
}

async fn send_msg<R, A, M>(
    app: &mut RouterIntoService<Body>,
    id: A::Id,
    msg: M,
) -> Result<Result<M::Result, ActorRuntimeError>, Box<dyn std::error::Error>>
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + serde::Serialize + serde::de::DeserializeOwned,
    M::Result: serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let request_dto = ActorMessageDto {
        id,
        message: msg,
    };

    let request_body = serde_json::to_vec(&request_dto)?;

    let uri = format!("/actors/{}/{}", A::name(), M::name());
    let request = Request::builder()
        .uri(uri)
        .header(http::header::CONTENT_TYPE, mime::APPLICATION_JSON.as_ref())
        .method(http::Method::POST)
        .body(Body::from(request_body))?;
    let response = ServiceExt::<Request<Body>>::ready(app)
        .await?
        .call(request)
        .await?;

    assert_that!(response.status(), eq(http::StatusCode::OK));

    let body = response.into_body().collect().await?.to_bytes();
    let body: ActorResponseDto<M::Result> = serde_json::from_slice(&body)?;

    Ok(body.payload)
}
