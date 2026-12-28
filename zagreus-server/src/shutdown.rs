use std::future::Future;

/// Installs the signal handlers right away. The future resolves to the name of the received signal.
#[cfg(unix)]
pub fn shutdown_signal() -> std::io::Result<impl Future<Output = std::io::Result<&'static str>>> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => Ok("SIGTERM"),
            _ = interrupt.recv() => Ok("SIGINT"),
        }
    })
}

#[cfg(not(unix))]
pub fn shutdown_signal() -> std::io::Result<impl Future<Output = std::io::Result<&'static str>>> {
    Ok(async { tokio::signal::ctrl_c().await.map(|()| "ctrl-c") })
}
