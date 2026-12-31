mod acceptor;
mod connector;
pub mod error;
mod metrics;
mod resolver;
// FIXME: uncomment this
// mod stream_ext;

use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::Arc,
};

use futures::FutureExt;
use snafu::ResultExt;
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tunelo_base::common::{HostAddress, ProxyStrategy};
use tunelo_filter::{FilterAction, HostFilter};

use self::{
    connector::{Connector, ProxyConnector},
    metrics::TransportMetrics,
    resolver::DummyResolver,
};
pub use self::{
    error::Error,
    resolver::{Resolver, TokioResolver, TrustDnsResolver},
    // FIXME: uncomment this
    // stream_ext::StatMonitor,
};

pub struct Transport<Stream> {
    metrics: TransportMetrics,
    resolver: Arc<dyn Resolver>,
    connector: Arc<dyn Connector<Stream = Stream, Error = Error>>,
    filter: Arc<dyn HostFilter>,
}

impl Transport<File> {
    pub fn open_device<P>(path: P, filter: Arc<dyn HostFilter>) -> Self
    where
        P: AsRef<Path>,
    {
        let metrics = TransportMetrics::new();
        let connector = connector::connect_fn(
            {
                let file_path = path.as_ref().to_path_buf();
                Box::new(move |_host: &HostAddress| {
                    let file_path = file_path.clone();
                    async move {
                        let null_file = File::open(&file_path)
                            .await
                            .context(error::OpenFileSnafu { file_path })?;
                        Ok(null_file)
                    }
                    .boxed()
                })
            },
            {
                let file_path = path.as_ref().to_path_buf();
                Box::new(move |_addr: &SocketAddr| {
                    let file_path = file_path.clone();
                    async move {
                        let null_file = File::open(&file_path)
                            .await
                            .context(error::OpenFileSnafu { file_path })?;
                        Ok(null_file)
                    }
                    .boxed()
                })
            },
        );

        let resolver = Arc::new(DummyResolver::new());
        Self { metrics, resolver, connector, filter }
    }

    #[inline]
    pub fn dev_random(filter: Arc<dyn HostFilter>) -> Self {
        Self::open_device(Path::new("/dev/random"), filter)
    }

    #[inline]
    pub fn dev_null(filter: Arc<dyn HostFilter>) -> Self {
        Self::open_device(Path::new("/dev/null"), filter)
    }
}

impl Transport<TcpStream> {
    pub fn direct(resolver: Arc<dyn Resolver>, filter: Arc<dyn HostFilter>) -> Self {
        let metrics = TransportMetrics::new();

        let connector = connector::connect_fn(
            Box::new(|host: &HostAddress| {
                let host = host.clone();
                async move {
                    TcpStream::connect(&host.to_string())
                        .await
                        .context(error::ConnectRemoteServerSnafu { host })
                }
                .boxed()
            }),
            Box::new(|addr: &SocketAddr| {
                let addr = *addr;
                async move {
                    TcpStream::connect(&addr)
                        .await
                        .context(error::ConnectRemoteServerSnafu { host: HostAddress::from(addr) })
                }
                .boxed()
            }),
        );

        Self { metrics, resolver, connector, filter }
    }

    /// Creates a new `Transport` via proxy.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ConnectForbiddenHosts`] if the proxy strategy contains
    /// forbidden hosts. Returns [`Error::CreateProxyConnector`] if the
    /// proxy connector cannot be created.
    pub fn proxy(
        resolver: Arc<dyn Resolver>,
        filter: Arc<dyn HostFilter>,
        strategy: Arc<ProxyStrategy>,
    ) -> Result<Self, Error> {
        let metrics = TransportMetrics::new();

        let (pass, denied_hosts) = filter.check_proxy_strategy(strategy.as_ref());
        if !pass {
            return Err(Error::ConnectForbiddenHosts { hosts: denied_hosts });
        }

        let connector = Arc::new(ProxyConnector::new(strategy)?);
        Ok(Self { metrics, resolver, connector, filter })
    }
}

// FIXME: re-implement this
// impl<Stream> StatMonitor for Transport<Stream>
// where
//     Stream: Unpin + AsyncRead + AsyncWrite,
// {
//     fn increase_tx(&mut self, n: usize) { self.metrics.increase_tx(n); }
//
//     fn increase_rx(&mut self, n: usize) { self.metrics.increase_rx(n); }
// }

impl<Stream> Transport<Stream>
where
    Stream: Unpin + AsyncRead + AsyncWrite,
{
    #[inline]
    #[must_use]
    pub fn resolver(&self) -> Arc<dyn Resolver> { self.resolver.clone() }

    #[inline]
    #[must_use]
    pub fn connector(&self) -> Arc<dyn Connector<Stream = Stream, Error = Error>> {
        self.connector.clone()
    }

    #[inline]
    #[must_use]
    pub fn filter(&self) -> Arc<dyn HostFilter> { self.filter.clone() }

    #[inline]
    #[must_use]
    pub const fn metrics(&self) -> &TransportMetrics { &self.metrics }

    #[must_use]
    pub fn stat_monitor(&self) -> TransportMetrics { self.metrics.clone() }

    /// Resolves a hostname to an IP address.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ResolveDomainName`] if the domain name cannot be
    /// resolved.
    pub async fn resolve_host(&self, host: &str) -> Result<IpAddr, Error> {
        let addrs = self.resolver.resolve(host).await?;
        if addrs.is_empty() {
            tracing::warn!("Failed to resolve domain name {host}");
            return Err(Error::ResolveDomainName { domain_name: host.to_owned() });
        }
        let addr = addrs[0];
        tracing::debug!("Resolved {host} => {addr}");
        Ok(addr)
    }

    /// Resolves a `HostAddress` to a `SocketAddr`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ResolveDomainName`] if a domain name cannot be
    /// resolved.
    pub async fn resolve(&self, host: &HostAddress) -> Result<SocketAddr, Error> {
        match host {
            HostAddress::Socket(addr) => Ok(*addr),
            HostAddress::DomainName(host, port) => {
                let addr = self.resolve_host(host).await?;
                Ok(SocketAddr::new(addr, *port))
            }
        }
    }

    /// Connects to a host through the transport.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ConnectForbiddenHosts`] if the host is denied by the
    /// filter. Returns an error if resolving or connecting fails.
    #[inline]
    pub async fn connect(&self, host: &HostAddress) -> Result<(Stream, HostAddress), Error> {
        if self.filter.filter_host_address(host) == FilterAction::Deny {
            let hosts = Vec::from([host.clone()]);
            return Err(Error::ConnectForbiddenHosts { hosts });
        }

        tracing::debug!("Try to connect remote host {host}");
        let host_addr = self.resolve(host).await?;
        let stream = match self.connector.connect_addr(&host_addr).await {
            Ok(stream) => stream,
            Err(err) => {
                tracing::error!("Failed to connect host: {host}, error: {err}");
                return Err(err);
            }
        };
        Ok((stream, host.clone()))
    }

    /// Connects to a socket address through the transport.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ConnectForbiddenHosts`] if the address is denied by the
    /// filter. Returns an error if connecting fails.
    #[inline]
    pub async fn connect_addr(&self, addr: &SocketAddr) -> Result<(Stream, SocketAddr), Error> {
        if self.filter.filter_socket(addr) == FilterAction::Deny {
            return Err(Error::ConnectForbiddenHosts { hosts: vec![(*addr).into()] });
        }

        tracing::debug!("Try to connect remote host {}", addr);
        let stream = match self.connector.connect_addr(addr).await {
            Ok(stream) => stream,
            Err(err) => {
                tracing::error!("Failed to connect host: {}, error: {:?}", addr, err);
                return Err(err);
            }
        };
        Ok((stream, *addr))
    }

    /// Relays data between a client and a remote stream.
    ///
    /// # Errors
    ///
    /// Returns an error if reading, writing, or shutting down streams fails.
    pub async fn relay<Client>(
        &self,
        client: Client,
        remote: Stream,
        on_finished: Option<Box<dyn FnOnce() + Send>>,
    ) -> Result<(), Error>
    where
        Client: Unpin + AsyncRead + AsyncWrite,
    {
        let (client_counter, _prev_count) = self.metrics.count_client();
        let (remote_counter, _prev_count) = self.metrics.count_remote();
        let (relay_counter, _prev_count) = self.metrics.count_relay();

        let (mut client_reader, mut client_writer) = tokio::io::split(client);
        let (mut remote_reader, mut remote_writer) = tokio::io::split(remote);

        {
            let half1 = tokio::io::copy(&mut client_reader, &mut remote_writer);
            let half2 = tokio::io::copy(&mut remote_reader, &mut client_writer);

            let _unused = futures::future::select(
                Box::pin(async move {
                    drop(half1.await);
                }),
                Box::pin(async move {
                    drop(half2.await);
                }),
            )
            .await;
        }

        if let Some(on_finished) = on_finished {
            on_finished();
        }

        let mut client = client_reader.unsplit(client_writer);
        let mut remote = remote_reader.unsplit(remote_writer);

        drop(remote.shutdown().await);
        drop(remote_counter);

        drop(client.shutdown().await);
        drop(client_counter);

        drop(relay_counter);

        Ok(())
    }
}
