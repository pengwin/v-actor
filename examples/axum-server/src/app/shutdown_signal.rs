use tokio::signal;

/// Completes when the process receives Ctrl+C or, on Unix, a terminate signal.
pub async fn wait_for_shutdown_signal() -> Result<(), Box<dyn std::error::Error>> {
    let ctrl_c = async {
        signal::ctrl_c().await?;
        Result::<(), Box<dyn std::error::Error>>::Ok(())
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())?
            .recv()
            .await;
        Result::<(), Box<dyn std::error::Error>>::Ok(())
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => Ok(()),
        res = terminate => Ok(res?),
    }
}
