use std::time::Duration;

use tokio::net::TcpStream;
use tunelo_base::HostAddress;

use crate::{Route, connector, error::Error, stream::ProxiedStream};

/// Builder for [`ProxyClient`].
#[derive(Clone, Debug, Default)]
pub struct ClientBuilder {
    connect_timeout: Option<Duration>,
}

impl ClientBuilder {
    /// Creates a new builder with default settings.
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Sets the timeout for establishing a proxied connection.
    ///
    /// The timeout applies to the whole connect + handshake operation.
    #[must_use]
    pub const fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// Builds a [`ProxyClient`] for the given route.
    #[must_use]
    pub const fn build(self, route: Route) -> ProxyClient {
        ProxyClient { route, connect_timeout: self.connect_timeout }
    }
}

/// A client for establishing TCP connections through a proxy route.
#[derive(Clone, Debug)]
pub struct ProxyClient {
    route: Route,
    connect_timeout: Option<Duration>,
}

impl ProxyClient {
    /// Creates a client for the given route.
    #[must_use]
    pub const fn new(route: Route) -> Self { Self { route, connect_timeout: None } }

    /// Returns a builder for configuring a [`ProxyClient`].
    #[must_use]
    pub fn builder() -> ClientBuilder { ClientBuilder::new() }

    /// Returns the configured route.
    #[must_use]
    pub const fn route(&self) -> &Route { &self.route }

    /// Sets the connect timeout.
    #[must_use]
    pub const fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// Connects to `target` through the configured proxy route.
    ///
    /// # Errors
    ///
    /// Returns an error if the proxy connection, handshake, or timeout fails.
    pub async fn connect_tcp(
        &self,
        target: HostAddress,
    ) -> Result<ProxiedStream<TcpStream>, Error> {
        let fut = connector::connect_tcp(&self.route, &target);
        let stream = match self.connect_timeout {
            Some(timeout) => {
                tokio::time::timeout(timeout, fut).await.map_err(|_| Error::Timeout)??
            }
            None => fut.await?,
        };
        Ok(ProxiedStream { inner: stream })
    }

    /// Connects to `target` through the configured proxy route.
    ///
    /// # Errors
    ///
    /// Returns an error if the proxy connection, handshake, or timeout fails.
    pub async fn connect(&self, target: &HostAddress) -> Result<ProxiedStream<TcpStream>, Error> {
        self.connect_tcp(target.clone()).await
    }

    /// Probes whether the configured route is reachable.
    ///
    /// For a single proxy this checks TCP connectivity to the proxy. For a
    /// chain this also establishes intermediate tunnels between hops.
    ///
    /// # Errors
    ///
    /// Returns an error if the route is empty, unreachable, or times out.
    pub async fn probe_liveness(&self) -> Result<(), Error> {
        let fut = connector::probe(&self.route);
        match self.connect_timeout {
            Some(timeout) => {
                tokio::time::timeout(timeout, fut).await.map_err(|_| Error::Timeout)?
            }
            None => fut.await,
        }
    }
}
