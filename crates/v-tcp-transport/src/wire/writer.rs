use std::io::IoSlice;

use tokio::{
    io::AsyncWriteExt,
    net::tcp::OwnedWriteHalf,
    sync::mpsc::{UnboundedReceiver, error::TryRecvError},
    task::JoinHandle,
};

/// Most frames written with one vectored write.
const BATCH: usize = 64;

/// Starts the task that writes the frames sent to `frames` on `half`. Frames that queued up
/// while it wrote go out together with one vectored write, so a busy connection makes few
/// system calls and an idle one writes a frame at once. The task ends when every sender is
/// gone or the connection fails.
pub fn spawn_writer(
    mut half: OwnedWriteHalf,
    mut frames: UnboundedReceiver<Vec<u8>>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut batch: Vec<Vec<u8>> = Vec::with_capacity(BATCH);
        while let Some(first) = frames.recv().await {
            batch.push(first);
            while batch.len() < BATCH {
                match frames.try_recv() {
                    Ok(frame) => batch.push(frame),
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
            if let Err(err) = write_all(&mut half, &batch).await {
                tracing::debug!(%err, "connection closed while writing");
                return;
            }
            batch.clear();
        }
        let _ = half.shutdown().await;
    })
}

async fn write_all(half: &mut OwnedWriteHalf, batch: &[Vec<u8>]) -> std::io::Result<()> {
    let mut slices: Vec<IoSlice<'_>> = batch.iter().map(|frame| IoSlice::new(frame)).collect();
    let mut rest = &mut slices[..];
    while !rest.is_empty() {
        let written = half.write_vectored(rest).await?;
        if written == 0 {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        IoSlice::advance_slices(&mut rest, written);
    }
    Ok(())
}
