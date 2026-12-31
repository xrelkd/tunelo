use std::{future::Future, path::Path, pin::Pin, sync::Arc};

use futures::future::join_all;
use snafu::ResultExt;
use tokio::sync::Mutex;
use tunelo_base::{authentication::AuthenticationManager, common::ProxyStrategy};
use tunelo_filter::SimpleFilter;
use tunelo_server::server::{http, socks};
use tunelo_transport::{Resolver, Transport};

pub use crate::config::Config;
use crate::{error, error::Error, shutdown, signal_handler};

type ServeFuture = Pin<Box<dyn Future<Output = Result<(), Error>> + Send>>;

pub async fn run<P: AsRef<Path>>(
    resolver: Arc<dyn Resolver>,
    config_file: Option<P>,
) -> Result<(), Error> {
    let config = match config_file {
        Some(path) => Config::load(&path)?,
        None => Config::default(),
    };

    let socks_server_config =
        if config.enable_socks() { config.socks_server.clone() } else { None };
    let http_server_config = if config.enable_http() { config.http_server.clone() } else { None };

    let authentication_manager = Arc::new(Mutex::new(AuthenticationManager::new()));
    let filter = {
        let mut f = SimpleFilter::deny_list();
        if let Some(config) = socks_server_config.as_ref() {
            f.add_socket(config.listen_socket());
        }
        if let Some(config) = http_server_config.as_ref() {
            f.add_socket(config.listen_socket());
        }
        Arc::new(f)
    };

    let transport = if config.upstream.is_empty() {
        Arc::new(Transport::direct(resolver, filter))
    } else {
        let strategy = if config.upstream.len() == 1 {
            ProxyStrategy::Single(config.upstream[0].clone())
        } else {
            ProxyStrategy::Chained(config.upstream.clone())
        };
        Arc::new(
            Transport::proxy(resolver, filter, Arc::new(strategy))
                .context(error::CreateTransportSnafu)?,
        )
    };

    let (shutdown_sender, mut shutdown_receiver) = shutdown::new();

    let mut futs: Vec<ServeFuture> = Vec::new();

    if let Some(config) = socks_server_config {
        let socks_serve = {
            let mut shutdown_receiver = shutdown_sender.subscribe();
            let server = socks::Server::new(
                config.into(),
                transport.clone(),
                authentication_manager.clone(),
            );

            let signal = async move {
                shutdown_receiver.wait().await;
            };
            Box::pin(async {
                server.serve_with_shutdown(signal).await.context(error::RunSocksServerSnafu)
            })
        };

        futs.push(socks_serve);
    }

    if let Some(config) = http_server_config {
        let http_serve = {
            let server = http::Server::new(config.into(), transport, authentication_manager);

            let signal = async move {
                shutdown_receiver.wait().await;
            };
            Box::pin(async {
                server.serve_with_shutdown(signal).await.context(error::RunHttpServerSnafu)
            })
        };

        futs.push(http_serve);
    }

    if futs.is_empty() {
        return Err(Error::NoProxyServer);
    }

    let _unused = signal_handler::start(Box::new(move || {
        shutdown_sender.shutdown();
    }));

    let handle = join_all(futs).await;
    let errors = handle.into_iter().filter_map(Result::err).collect::<Vec<_>>();
    if errors.is_empty() { Ok(()) } else { Err(Error::Collection { errors }) }
}
