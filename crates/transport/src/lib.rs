pub mod acceptor;
mod connector;
pub mod error;
mod metrics;
pub mod relay;
mod resolver;

use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};

use futures::FutureExt;
use snafu::ResultExt;
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tunelo_base::{HostAddress, Route};
use tunelo_filter::{FilterAction, HostFilter};

use self::{
    connector::{Connector, ProxyConnector},
    metrics::TransportMetrics,
};
pub use self::{
    error::Error,
    relay::RelayReport,
    resolver::{DummyResolver, HickoryResolver, Resolver, TokioResolver},
};

pub struct Transport<Stream> {
    metrics: TransportMetrics,
    resolver: Arc<dyn Resolver>,
    connector: Arc<dyn Connector<Stream = Stream, Error = Error>>,
    filter: Arc<dyn HostFilter>,
    connect_timeout: Option<Duration>,
    idle_timeout: Option<Duration>,
}

impl<Stream> Transport<Stream>
where
    Stream: Unpin + AsyncRead + AsyncWrite,
{
    #[must_use]
    pub fn new(
        resolver: Arc<dyn Resolver>,
        connector: Arc<dyn Connector<Stream = Stream, Error = Error>>,
        filter: Arc<dyn HostFilter>,
    ) -> Self {
        Self {
            metrics: TransportMetrics::new(),
            resolver,
            connector,
            filter,
            connect_timeout: None,
            idle_timeout: None,
        }
    }

    #[must_use]
    pub const fn with_timeouts(
        mut self,
        connect_timeout: Option<Duration>,
        idle_timeout: Option<Duration>,
    ) -> Self {
        self.connect_timeout = connect_timeout;
        self.idle_timeout = idle_timeout;
        self
    }
}

impl Transport<File> {
    /// Opens a file-backed transport.
    ///
    /// Each connection attempt opens `path` as the resulting stream.
    ///
    /// This is mainly useful for tests, local smoke checks, or sink/source
    /// style integrations (for example `/dev/null` or `/dev/random`).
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
                        let file = File::open(&file_path)
                            .await
                            .context(error::OpenFileSnafu { file_path })?;
                        Ok(file)
                    }
                    .boxed()
                })
            },
            {
                let file_path = path.as_ref().to_path_buf();
                Box::new(move |_addr: &SocketAddr| {
                    let file_path = file_path.clone();
                    async move {
                        let file = File::open(&file_path)
                            .await
                            .context(error::OpenFileSnafu { file_path })?;
                        Ok(file)
                    }
                    .boxed()
                })
            },
        );

        let resolver = Arc::new(DummyResolver);
        Self { metrics, resolver, connector, filter, connect_timeout: None, idle_timeout: None }
    }

    #[inline]
    #[must_use]
    pub fn dev_random(filter: Arc<dyn HostFilter>) -> Self {
        Self::open_device(Path::new("/dev/random"), filter)
    }

    #[inline]
    #[must_use]
    pub fn dev_null(filter: Arc<dyn HostFilter>) -> Self {
        Self::open_device(Path::new("/dev/null"), filter)
    }
}

impl Transport<TcpStream> {
    #[must_use]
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

        Self { metrics, resolver, connector, filter, connect_timeout: None, idle_timeout: None }
    }

    /// Creates a new `Transport` via proxy.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ConnectForbiddenHosts`] if the proxy route contains
    /// forbidden hosts.
    pub fn proxy(
        resolver: Arc<dyn Resolver>,
        filter: Arc<dyn HostFilter>,
        route: &Route,
    ) -> Result<Self, Error> {
        let metrics = TransportMetrics::new();

        let (pass, denied_hosts) = filter.check_route(route);
        if !pass {
            return Err(Error::ConnectForbiddenHosts { hosts: denied_hosts });
        }

        let connector = Arc::new(ProxyConnector::new(route));
        Ok(Self { metrics, resolver, connector, filter, connect_timeout: None, idle_timeout: None })
    }
}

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
            HostAddress::DomainName { host, port } => {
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
            return Err(Error::ConnectForbiddenHosts { hosts: vec![host.clone()] });
        }

        let host_addr = self.resolve(host).await?;
        let stream = self.connect_socket_logged(&host_addr, host).await?;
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

        let stream = self.connect_socket_logged(addr, addr).await?;
        Ok((stream, *addr))
    }

    async fn connect_socket_logged(
        &self,
        addr: &SocketAddr,
        target: &(impl std::fmt::Display + Sync),
    ) -> Result<Stream, Error> {
        tracing::debug!("Try to connect remote host {target}");
        let connect_fut = self.connector.connect_addr(addr);
        let result = if let Some(timeout) = self.connect_timeout {
            match tokio::time::timeout(timeout, connect_fut).await {
                Ok(res) => res,
                Err(_elapsed) => {
                    tracing::warn!(%target, timeout_ms = duration_millis_u64(timeout), "connect timeout");
                    Err(Error::ConnectRemoteServerTimeout {
                        host: HostAddress::from(*addr),
                        timeout_ms: duration_millis_u64(timeout),
                    })
                }
            }
        } else {
            connect_fut.await
        };

        match result {
            Ok(stream) => Ok(stream),
            Err(err) => {
                tracing::error!("Failed to connect host: {target}, error: {err}");
                Err(err)
            }
        }
    }

    /// Relays data between a client and a remote stream through the default
    /// pipe.
    ///
    /// # Errors
    ///
    /// Returns an error if the relay fails.
    pub async fn relay<Client>(
        &self,
        mut client: Client,
        mut remote: Stream,
        on_finished: Option<Box<dyn FnOnce() + Send>>,
    ) -> Result<RelayReport, Error>
    where
        Client: Unpin + AsyncRead + AsyncWrite,
        Stream: Unpin + AsyncRead + AsyncWrite,
    {
        let (_client_counter, _prev_count) = self.metrics.count_client();
        let (_remote_counter, _prev_count) = self.metrics.count_remote();
        let (_relay_counter, _prev_count) = self.metrics.count_relay();

        let relay_result = if let Some(idle_timeout) = self.idle_timeout {
            match relay::relay_with_idle_timeout(&mut client, &mut remote, idle_timeout).await {
                Ok(report) => Ok(report),
                Err(relay::RelayError::IdleTimeout { timeout, report }) => {
                    tracing::warn!(
                        timeout_ms = duration_millis_u64(timeout),
                        client_to_upstream = report.client_to_upstream,
                        upstream_to_client = report.upstream_to_client,
                        "relay idle timeout"
                    );
                    Err(Error::RelayIdleTimeout { timeout_ms: duration_millis_u64(timeout) })
                }
                Err(relay::RelayError::Io { source, .. }) => Err(Error::RelayIo { source }),
            }
        } else {
            tokio::io::copy_bidirectional(&mut client, &mut remote)
                .await
                .map(|(client_to_upstream, upstream_to_client)| RelayReport {
                    client_to_upstream,
                    upstream_to_client,
                })
                .map_err(|source| Error::RelayIo { source })
        };

        if let Some(on_finished) = on_finished {
            on_finished();
        }

        drop(client.shutdown().await);
        drop(remote.shutdown().await);

        relay_result
    }
}

fn duration_millis_u64(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::{
        net::{IpAddr, Ipv4Addr, SocketAddr},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
    };

    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
    use tunelo_filter::HostFilter;

    use super::{Error, FilterAction, HostAddress, Resolver, TokioResolver, Transport, resolver};
    use crate::connector::{self, Connector};

    #[derive(Clone)]
    struct FixedResolver {
        addrs: Vec<IpAddr>,
    }

    impl FixedResolver {
        fn new(addrs: Vec<IpAddr>) -> Self { Self { addrs } }
    }

    impl Resolver for FixedResolver {
        fn resolve(&self, _host: &str) -> resolver::Resolve {
            let addrs = self.addrs.clone();
            Box::pin(async move { Ok(addrs) })
        }
    }

    #[derive(Clone)]
    struct AllowAllFilter;

    impl HostFilter for AllowAllFilter {
        fn filter_socket(&self, _socket: &SocketAddr) -> FilterAction { FilterAction::Allow }

        fn filter_host(&self, _host: &str, _port: u16) -> FilterAction { FilterAction::Allow }

        fn filter_hostname(&self, _hostname: &str) -> FilterAction { FilterAction::Allow }

        fn filter_address(&self, _addr: &IpAddr) -> FilterAction { FilterAction::Allow }

        fn filter_port(&self, _port: u16) -> FilterAction { FilterAction::Allow }
    }

    #[derive(Clone)]
    struct DenyAllFilter;

    impl HostFilter for DenyAllFilter {
        fn filter_socket(&self, _socket: &SocketAddr) -> FilterAction { FilterAction::Deny }

        fn filter_host(&self, _host: &str, _port: u16) -> FilterAction { FilterAction::Deny }

        fn filter_hostname(&self, _hostname: &str) -> FilterAction { FilterAction::Deny }

        fn filter_address(&self, _addr: &IpAddr) -> FilterAction { FilterAction::Deny }

        fn filter_port(&self, _port: u16) -> FilterAction { FilterAction::Deny }
    }

    struct AddrConnector;

    impl Connector for AddrConnector {
        type Error = Error;
        type Stream = tokio::io::DuplexStream;

        fn connect(&self, _host: &HostAddress) -> connector::Connect<Self::Stream, Self::Error> {
            Box::pin(async move {
                let (_peer, stream) = duplex(64);
                Ok(stream)
            })
        }

        fn connect_addr(
            &self,
            _addr: &SocketAddr,
        ) -> connector::Connect<Self::Stream, Self::Error> {
            Box::pin(async move {
                let (_peer, stream) = duplex(64);
                Ok(stream)
            })
        }
    }

    fn test_transport() -> Transport<tokio::io::DuplexStream> {
        Transport::new(
            Arc::new(FixedResolver::new(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)])),
            Arc::new(AddrConnector),
            Arc::new(AllowAllFilter),
        )
    }

    #[tokio::test]
    async fn resolve_host_returns_first_address() -> Result<(), Box<dyn std::error::Error>> {
        let transport = Transport::new(
            Arc::new(FixedResolver::new(vec![
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
            ])),
            Arc::new(AddrConnector),
            Arc::new(AllowAllFilter),
        );

        let addr = transport.resolve_host("example.com").await?;
        assert_eq!(addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        Ok(())
    }

    #[tokio::test]
    async fn resolve_host_rejects_empty_result() {
        let transport = Transport::new(
            Arc::new(FixedResolver::new(vec![])),
            Arc::new(AddrConnector),
            Arc::new(AllowAllFilter),
        );

        let err = transport.resolve_host("example.com").await.unwrap_err();
        assert!(matches!(err, Error::ResolveDomainName { .. }));
    }

    #[tokio::test]
    async fn resolve_socket_address_passthrough() -> Result<(), Box<dyn std::error::Error>> {
        let transport = test_transport();
        let socket = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));

        let resolved = transport.resolve(&HostAddress::from(socket)).await?;
        assert_eq!(resolved, socket);
        Ok(())
    }

    #[tokio::test]
    async fn resolve_domain_uses_resolver_and_port() -> Result<(), Box<dyn std::error::Error>> {
        let transport = test_transport();
        let host = HostAddress::new("example.com", 443);

        let resolved = transport.resolve(&host).await?;
        assert_eq!(resolved, SocketAddr::from((Ipv4Addr::LOCALHOST, 443)));
        Ok(())
    }

    #[tokio::test]
    async fn connect_addr_denied_by_filter() {
        let transport = Transport::new(
            Arc::new(FixedResolver::new(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)])),
            Arc::new(AddrConnector),
            Arc::new(DenyAllFilter),
        );

        let err = transport
            .connect_addr(&SocketAddr::from((Ipv4Addr::LOCALHOST, 8080)))
            .await
            .unwrap_err();
        assert!(matches!(err, Error::ConnectForbiddenHosts { .. }));
    }

    #[tokio::test]
    async fn connect_denied_by_filter() {
        let transport = Transport::new(
            Arc::new(FixedResolver::new(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)])),
            Arc::new(AddrConnector),
            Arc::new(DenyAllFilter),
        );

        let err = transport.connect(&HostAddress::new("example.com", 443)).await.unwrap_err();
        assert!(matches!(err, Error::ConnectForbiddenHosts { .. }));
    }

    #[tokio::test]
    async fn relay_copies_data_bidirectionally() -> Result<(), Box<dyn std::error::Error>> {
        let transport = test_transport();
        let (mut client, client_peer) = duplex(64);
        let (mut remote, remote_peer) = duplex(64);

        let relay =
            tokio::spawn(async move { transport.relay(client_peer, remote_peer, None).await });

        client.write_all(b"ping").await?;
        let mut buf = [0_u8; 4];
        let _n = remote.read_exact(&mut buf).await?;
        assert_eq!(&buf, b"ping");

        remote.write_all(b"pong").await?;
        let mut buf = [0_u8; 4];
        let _n = client.read_exact(&mut buf).await?;
        assert_eq!(&buf, b"pong");

        drop(client);
        drop(remote);

        let report = relay.await??;
        assert_eq!(report.client_to_upstream, 4);
        assert_eq!(report.upstream_to_client, 4);
        Ok(())
    }

    #[tokio::test]
    async fn relay_calls_on_finished_callback() -> Result<(), Box<dyn std::error::Error>> {
        let transport = test_transport();
        let (client, client_peer) = duplex(64);
        let (remote, remote_peer) = duplex(64);
        let called = Arc::new(AtomicBool::new(false));
        let called_clone = Arc::clone(&called);

        drop(client);
        drop(remote);

        let _report = transport
            .relay(
                client_peer,
                remote_peer,
                Some(Box::new(move || {
                    called_clone.store(true, Ordering::SeqCst);
                })),
            )
            .await?;

        assert!(called.load(Ordering::SeqCst));
        Ok(())
    }

    #[test]
    fn direct_transport_can_be_constructed() {
        let _transport =
            Transport::direct(Arc::new(TokioResolver::new()), Arc::new(AllowAllFilter));
    }

    #[tokio::test]
    async fn dev_null_connect_reads_eof() -> Result<(), Box<dyn std::error::Error>> {
        let transport = Transport::dev_null(Arc::new(AllowAllFilter));
        let (mut stream, _addr) = transport
            .connect(&HostAddress::from(SocketAddr::from((Ipv4Addr::LOCALHOST, 9))))
            .await?;

        let mut buf = [0_u8; 8];
        let n = stream.read(&mut buf).await?;
        assert_eq!(n, 0, "/dev/null should return EOF immediately");
        Ok(())
    }

    #[tokio::test]
    async fn dev_random_connect_reads_bytes() -> Result<(), Box<dyn std::error::Error>> {
        let transport = Transport::dev_random(Arc::new(AllowAllFilter));
        let (mut stream, _addr) = transport
            .connect(&HostAddress::from(SocketAddr::from((Ipv4Addr::LOCALHOST, 9))))
            .await?;

        let mut buf = [0_u8; 16];
        let _n = stream.read_exact(&mut buf).await?;
        assert_eq!(buf.len(), 16);
        Ok(())
    }

    #[tokio::test]
    async fn open_device_reads_file_contents() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join("tunelo-transport-open-device-test.bin");
        std::fs::write(&path, b"hello-file-transport")?;

        let transport = Transport::open_device(&path, Arc::new(AllowAllFilter));
        let (mut stream, _addr) = transport.connect(&HostAddress::new("example.com", 80)).await?;

        let mut buf = String::new();
        let _n = stream.read_to_string(&mut buf).await?;
        assert_eq!(buf, "hello-file-transport");

        drop(std::fs::remove_file(path));
        Ok(())
    }

    #[tokio::test]
    async fn file_transport_respects_filter_deny() {
        let path = std::env::temp_dir().join("tunelo-transport-deny-test.bin");
        std::fs::write(&path, b"unused").expect("write temp file");

        let transport = Transport::open_device(&path, Arc::new(DenyAllFilter));
        let err = transport
            .connect(&HostAddress::from(SocketAddr::from((Ipv4Addr::LOCALHOST, 1))))
            .await
            .unwrap_err();

        assert!(matches!(err, Error::ConnectForbiddenHosts { .. }));
        drop(std::fs::remove_file(path));
    }

    #[tokio::test]
    async fn open_device_missing_file_returns_open_file_error() {
        let path = std::env::temp_dir().join("tunelo-transport-missing-file.bin");
        drop(std::fs::remove_file(&path));

        let transport = Transport::open_device(&path, Arc::new(AllowAllFilter));
        let err = transport
            .connect(&HostAddress::from(SocketAddr::from((Ipv4Addr::LOCALHOST, 9))))
            .await
            .unwrap_err();

        assert!(matches!(err, Error::OpenFile { .. }));
    }
}
