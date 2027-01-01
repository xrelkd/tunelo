use std::{net::SocketAddr, time::Duration};

use tunelo_base::ProxyEndpoint;
use tunelo_protocol::socks::SocksVersion;

/// Runtime configuration for the server engine (no serde).
#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub shutdown: ShutdownConfig,
    pub listeners: Vec<ListenerConfig>,
    pub upstream: UpstreamConfig,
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

#[derive(Clone, Debug, Default)]
pub struct UpstreamConfig {
    pub mode: UpstreamMode,
    pub chain: Vec<ProxyEndpoint>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UpstreamMode {
    #[default]
    Direct,
    Chain,
}
