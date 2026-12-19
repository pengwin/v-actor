use std::rc::Rc;

use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
};
use v_core::{
    cluster::{ClusterError, RaftInbox},
    utils::BoxedSendFuture,
};

use super::handler::RequestHandler;

type Delivery = (Vec<u8>, oneshot::Sender<Result<Vec<u8>, ClusterError>>);

/// Takes the Raft messages of other nodes from any thread to the thread of the consensus.
pub struct ChannelInbox {
    deliveries: mpsc::UnboundedSender<Delivery>,
}

impl ChannelInbox {
    /// The inbox, and the task on the current thread that hands every message to `handler`,
    /// each in a task of its own so that a slow change holds up no heartbeat.
    pub fn start(handler: Rc<RequestHandler>) -> (Self, JoinHandle<()>) {
        let (deliveries, mut received) = mpsc::unbounded_channel::<Delivery>();
        let task = tokio::task::spawn_local(async move {
            while let Some((request, reply)) = received.recv().await {
                let handler = Rc::clone(&handler);
                tokio::task::spawn_local(async move {
                    let _ = reply.send(handler.handle(&request).await);
                });
            }
        });
        (Self { deliveries }, task)
    }
}

impl RaftInbox for ChannelInbox {
    fn deliver(&self, request: Vec<u8>) -> BoxedSendFuture<'static, Result<Vec<u8>, ClusterError>> {
        let deliveries = self.deliveries.clone();
        Box::pin(async move {
            let stopped = || ClusterError::Membership("the consensus stopped".to_owned());
            let (reply, answer) = oneshot::channel();
            deliveries.send((request, reply)).map_err(|_| stopped())?;
            answer.await.map_err(|_| stopped())?
        })
    }
}
