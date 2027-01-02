use std::path::Path;

use tunelo_server::config as domain;

use crate::{
    cli::{Cli, config},
    config as app_config,
    error::Error,
};

pub fn serve(config: Option<&Path>, cli: &Cli) -> Result<(), Error> {
    let explicit = config.or(cli.config.as_deref());
    let path = app_config::resolve_config_path(explicit);
    let mut cfg = config::load_or_default(&path, explicit.is_some())?;
    cli.apply_log_overrides(&mut cfg);
    cfg.log.init();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .thread_name("tunelo-server")
        .enable_all()
        .build()
        .map_err(|source| Error::Runtime { source })?;
    let domain_cfg = cfg.try_into_domain().map_err(|reason| Error::InvalidConfig { reason })?;
    rt.block_on(run_server(domain_cfg))
}

#[inline]
async fn run_server(cfg: domain::ServerConfig) -> Result<(), Error> {
    tracing::info!("Starting tunelo-server");

    let server = tunelo_server::engine::ServerBuilder::new(cfg)
        .build()
        .map_err(|source| Error::Engine { source })?;
    let handle = server.handle().clone();
    let run = server.run();
    tokio::pin!(run);

    tokio::select! {
        res = &mut run => {
            res.map_err(|source| Error::Engine { source })?;
        }
        () = wait_for_signal() => {
            handle.shutdown();
            run.await.map_err(|source| Error::Engine { source })?;
        }
    }

    tracing::info!("tunelo-server stopped");
    Ok(())
}

#[cfg(unix)]
async fn wait_for_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let mut sigterm = match signal(SignalKind::terminate()) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("Failed to install SIGTERM handler: {e}");
            std::future::pending::<()>().await;
            return;
        }
    };
    let mut sigint = match signal(SignalKind::interrupt()) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("Failed to install SIGINT handler: {e}");
            std::future::pending::<()>().await;
            return;
        }
    };

    tokio::select! {
        _ = sigterm.recv() => tracing::info!("SIGTERM received, requesting graceful shutdown"),
        _ = sigint.recv() => tracing::info!("SIGINT received, requesting graceful shutdown"),
    }
}

#[cfg(not(unix))]
async fn wait_for_signal() {
    if let Err(e) = tokio::signal::ctrl_c().await {
        tracing::error!("Failed to listen for Ctrl+C: {e}");
        std::future::pending::<()>().await;
    }
    tracing::info!("Ctrl+C received, requesting graceful shutdown");
}
