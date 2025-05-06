use reqwest::Url;
use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

/// Url for the send message endpoint
pub fn actor_send_uri<R, A, M>(base_url: &Url) -> Url
where
    R: AsyncRuntime,
    A: VirtualActor,
    A::Envelope<R>: FromMessage<R, M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    <A as VirtualActor>::Envelope<R>: FromMessage<R, M>,
{
    let mut url = base_url.clone();
    url.set_path(&format!("/actor/{}/send/{}", A::name(), M::name()));
    url
}

/// Url for the dispatch message endpoint
pub fn actor_dispatch_uri<R, A, M>(base_url: &Url) -> Url
where
    R: AsyncRuntime,
    A: VirtualActor,
    A::Envelope<R>: FromMessage<R, M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    <A as VirtualActor>::Envelope<R>: FromMessage<R, M>,
{
    let mut url = base_url.clone();
    url.set_path(&format!("/actor/{}/dispatch/{}", A::name(), M::name()));
    url
}
