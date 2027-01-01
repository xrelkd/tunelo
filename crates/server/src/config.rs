use std::{net::SocketAddr, time::Duration};

use tunelo_base::ProxyEndpoint;
use tunelo_protocol::socks::SocksVersion;

/// Runtime configuration for the server engine (no serde).
#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub shutdown: ShutdownConfig,
    pub listeners: Vec<ListenerConfig>,
    /// Optional upstream proxy chain. `None` means direct connections.
    pub upstream: Option<UpstreamConfig>,
}

#[derive(Clone, Debug)]
pub struct ShutdownConfig {
    pub drain_timeout: Duration,
}

impl Default for ShutdownConfig {
    fn default() -> Self { Self { drain_timeout: Duration::from_secs(30) } }
}

#[derive(Clone, Debug)]
pub enum ListenerConfig {
    Socks(SocksListenerConfig),
    Http(HttpListenerConfig),
}

#[derive(Clone, Debug)]
pub struct SocksListenerConfig {
    pub name: String,
    pub listen: SocketAddr,
    pub supported_versions: Vec<SocksVersion>,
}

#[derive(Clone, Debug)]
pub struct HttpListenerConfig {
    pub name: String,
    pub listen: SocketAddr,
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
