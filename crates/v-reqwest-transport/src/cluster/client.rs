use std::time::Duration;

use reqwest::Url;
use serde_json::value::RawValue;
use v_axum_transport::utils::{CLUSTER_DIRECTORY_URI, cluster_message_uri};
use v_core::{
    cluster::{
        ClusterError, ClusterNode, DirectoryClient, DirectoryReply, DirectoryRequest,
        HostedMessage, HostedReply, JsonCodec, MessageClient,
    },
    message::{FromMessage, Message},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

/// How long a request may wait for its answer. A node answers `Watch` only once an instance
/// ended, after it handled what it accepted, so this bounds a graceful stop as well; a request
/// that timed out is sent again.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Reaches the other nodes of a cluster over HTTP, at the endpoints of their configuration.
#[derive(Clone)]
pub struct ReqwestClusterClient {
    client: reqwest::Client,
}

impl ReqwestClusterClient {
    /// Creates a client with its own connection pool.
    ///
    /// # Errors
    ///
    /// Returns an error if the HTTP client cannot be created.
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self { client })
    }

    /// Creates a client over `client`.
    #[must_use]
    pub const fn with_client(client: reqwest::Client) -> Self {
        Self { client }
    }

    fn url(node: &ClusterNode, path: &str) -> Result<Url, ClusterError> {
        let mut url = Url::parse(&node.endpoint.endpoint).map_err(|err| {
            ClusterError::Transport(format!("bad endpoint of {}: {err}", node.id))
        })?;
        url.set_path(path);
        Ok(url)
    }

    async fn post<B, R>(&self, url: Url, body: &B) -> Result<R, ClusterError>
    where
        B: serde::Serialize + Sync,
        R: serde::de::DeserializeOwned,
    {
        let transport = |err: reqwest::Error| ClusterError::Transport(err.to_string());
        let response = self
            .client
            .post(url)
            .json(body)
            .send()
            .await
            .map_err(transport)?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(ClusterError::Transport(format!("HTTP {status}: {body}")));
        }
        response.json().await.map_err(transport)
    }
}

impl DirectoryClient for ReqwestClusterClient {
    fn call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: &'a DirectoryRequest,
    ) -> BoxedSendFuture<'a, Result<DirectoryReply, ClusterError>> {
        Box::pin(async move {
            let url = Self::url(node, CLUSTER_DIRECTORY_URI)?;
            self.post(url, request).await
        })
    }
}

impl MessageClient for ReqwestClusterClient {
    type Codec = JsonCodec;

    fn deliver<'a, A, M>(
        &'a self,
        node: &'a ClusterNode,
        id: &'a A::Id,
        generation: u64,
        message: &'a [u8],
        wait_reply: bool,
    ) -> BoxedSendFuture<'a, Result<HostedReply<Option<M::Result>>, ClusterError>>
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        Box::pin(async move {
            let url = Self::url(node, &cluster_message_uri::<A, M>(wait_reply))?;
            // The message is JSON already; it goes into the body as it is.
            let message = serde_json::from_slice::<&RawValue>(message)
                .map_err(|err| ClusterError::Serialization(err.to_string()))?;
            let body = HostedMessage {
                id,
                generation,
                message,
            };
            self.post(url, &body).await
        })
    }
}
