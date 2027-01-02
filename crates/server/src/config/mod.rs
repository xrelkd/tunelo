#[cfg(test)]
mod tests;

use std::{net::SocketAddr, time::Duration};

pub use tunelo_base::InboundProtocol;
use tunelo_base::ProxyEndpoint;
use tunelo_filter::AclFilter;

/// Runtime configuration for the server engine (no serde).
#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub shutdown: ShutdownConfig,
    pub listeners: Vec<ListenerConfig>,
    /// Optional upstream proxy chain. `None` means direct connections.
    pub upstream: Option<UpstreamConfig>,
    pub limits: LimitsConfig,
    pub timeouts: TimeoutsConfig,
    pub acl: AclConfig,
}

#[derive(Clone, Debug)]
pub struct AclConfig {
    pub client: AclFilter,
    pub destination: AclFilter,
}

impl Default for AclConfig {
    fn default() -> Self {
        Self { client: AclFilter::allow_all(), destination: AclFilter::allow_all() }
    }
}

#[derive(Clone, Debug)]
pub struct ShutdownConfig {
    pub drain_timeout: Duration,
}

impl Default for ShutdownConfig {
    fn default() -> Self { Self { drain_timeout: Duration::from_secs(30) } }
}

#[derive(Clone, Debug)]
pub struct LimitsConfig {
    pub max_connections: usize,
    pub max_connections_per_listener: Option<usize>,
}

impl Default for LimitsConfig {
    fn default() -> Self { Self { max_connections: 1024, max_connections_per_listener: None } }
}

#[derive(Clone, Debug)]
pub struct TimeoutsConfig {
    pub connect: Duration,
    pub idle: Duration,
}

impl Default for TimeoutsConfig {
    fn default() -> Self {
        Self { connect: Duration::from_secs(10), idle: Duration::from_secs(300) }
    }
}

#[derive(Clone, Debug)]
pub struct ListenerConfig {
    pub name: String,
    pub listen: SocketAddr,
    pub protocols: Vec<InboundProtocol>,
}

impl ListenerConfig {
    #[must_use]
    pub fn supports_socks4a(&self) -> bool { self.protocols.contains(&InboundProtocol::Socks4a) }

    #[must_use]
    pub fn supports_socks5(&self) -> bool { self.protocols.contains(&InboundProtocol::Socks5) }

    #[must_use]
    pub fn supports_http(&self) -> bool { self.protocols.contains(&InboundProtocol::Http) }

    #[must_use]
    pub fn has_socks(&self) -> bool { self.supports_socks4a() || self.supports_socks5() }
}

/// Upstream proxy chain configuration.
///
/// When present in [`ServerConfig`], outbound connections are routed through
/// these proxies in order.
#[derive(Clone, Debug)]
pub struct UpstreamConfig {
    /// Ordered upstream proxy endpoints (non-empty).
    pub proxies: Vec<ProxyEndpoint>,
}
