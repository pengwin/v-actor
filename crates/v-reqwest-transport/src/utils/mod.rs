use reqwest::Url;
use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

use v_axum_transport::utils::actor_dispatch_uri as axum_actor_dispatch_uri;
use v_axum_transport::utils::actor_send_uri as axum_actor_send_uri;

/// Url for the send message endpoint
pub fn actor_send_uri< A, M>(base_url: &Url) -> Url
where
    
    A: VirtualActor,
    A::Envelope: FromMessage< M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    <A as VirtualActor>::Envelope: FromMessage< M>,
{
    let mut url = base_url.clone();
    url.set_path(&axum_actor_send_uri::< A, M>());
    url
}

/// Url for the dispatch message endpoint
pub fn actor_dispatch_uri< A, M>(base_url: &Url) -> Url
where
    
    A: VirtualActor,
    A::Envelope: FromMessage< M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    <A as VirtualActor>::Envelope: FromMessage< M>,
{
    let mut url = base_url.clone();
    url.set_path(&axum_actor_dispatch_uri::< A, M>());
    url
}
