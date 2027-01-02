use std::net::SocketAddr;

use serde::{Deserialize, Serialize};
use tunelo_protocol::socks::SocksVersion;
use tunelo_server::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ListenerConfig {
    Socks(SocksListenerConfig),
    Http(HttpListenerConfig),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SocksListenerConfig {
    #[serde(default = "default_socks_name")]
    pub name: String,
    #[serde(default = "default_socks_listen")]
    pub listen: SocketAddr,
    #[serde(default = "default_socks_protocols")]
    pub protocols: Vec<SocksProtocol>,
}

fn default_socks_name() -> String { "socks-main".to_owned() }
fn default_socks_listen() -> SocketAddr { "127.0.0.1:1080".parse().expect("valid socket") }
fn default_socks_protocols() -> Vec<SocksProtocol> {
    vec![SocksProtocol::Socks4a, SocksProtocol::Socks5]
}

impl Default for SocksListenerConfig {
    fn default() -> Self {
        Self {
            name: default_socks_name(),
            listen: default_socks_listen(),
            protocols: default_socks_protocols(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum SocksProtocol {
    Socks4a,
    Socks5,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HttpListenerConfig {
    #[serde(default = "default_http_name")]
    pub name: String,
    #[serde(default = "default_http_listen")]
    pub listen: SocketAddr,
}

fn default_http_name() -> String { "http-main".to_owned() }
fn default_http_listen() -> SocketAddr { "127.0.0.1:3128".parse().expect("valid socket") }

impl Default for HttpListenerConfig {
    fn default() -> Self { Self { name: default_http_name(), listen: default_http_listen() } }
}

impl From<ListenerConfig> for domain::ListenerConfig {
    fn from(value: ListenerConfig) -> Self {
        match value {
            ListenerConfig::Socks(s) => Self::Socks(s.into()),
            ListenerConfig::Http(h) => Self::Http(h.into()),
        }
    }
}

impl From<SocksListenerConfig> for domain::SocksListenerConfig {
    fn from(value: SocksListenerConfig) -> Self {
        let mut supported_versions = Vec::new();
        for p in value.protocols {
            match p {
                SocksProtocol::Socks4a => supported_versions.push(SocksVersion::V4),
                SocksProtocol::Socks5 => supported_versions.push(SocksVersion::V5),
            }
        }
        Self { name: value.name, listen: value.listen, supported_versions }
    }
}

impl From<HttpListenerConfig> for domain::HttpListenerConfig {
    fn from(value: HttpListenerConfig) -> Self { Self { name: value.name, listen: value.listen } }
}
