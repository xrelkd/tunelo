use std::net::SocketAddr;

use serde::{Deserialize, Serialize};
use tunelo_server::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ListenerConfig {
    Socks(SocksListenerConfig),
    Http(HttpListenerConfig),
    Mixed(MixedListenerConfig),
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

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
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

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MixedListenerConfig {
    #[serde(default = "default_mixed_name")]
    pub name: String,
    #[serde(default = "default_mixed_listen")]
    pub listen: SocketAddr,
    #[serde(default = "default_mixed_protocols")]
    pub protocols: Vec<InboundProtocol>,
}

fn default_mixed_name() -> String { "mixed-main".to_owned() }
fn default_mixed_listen() -> SocketAddr { "127.0.0.1:7890".parse().expect("valid socket") }
fn default_mixed_protocols() -> Vec<InboundProtocol> {
    vec![InboundProtocol::Socks4a, InboundProtocol::Socks5, InboundProtocol::Http]
}

impl Default for MixedListenerConfig {
    fn default() -> Self {
        Self {
            name: default_mixed_name(),
            listen: default_mixed_listen(),
            protocols: default_mixed_protocols(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum InboundProtocol {
    Socks4a,
    Socks5,
    Http,
}

impl ListenerConfig {
    #[must_use]
    pub const fn name(&self) -> &str {
        match self {
            Self::Socks(s) => s.name.as_str(),
            Self::Http(h) => h.name.as_str(),
            Self::Mixed(m) => m.name.as_str(),
        }
    }

    #[must_use]
    pub const fn listen(&self) -> SocketAddr {
        match self {
            Self::Socks(s) => s.listen,
            Self::Http(h) => h.listen,
            Self::Mixed(m) => m.listen,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Socks(s) => {
                if s.protocols.is_empty() {
                    return Err(format!(
                        "listener `{}`: socks protocols must not be empty",
                        s.name
                    ));
                }
                let mut seen = std::collections::HashSet::new();
                for p in &s.protocols {
                    if !seen.insert(*p) {
                        return Err(format!(
                            "listener `{}`: duplicate socks protocol `{}`",
                            s.name,
                            protocol_name(*p)
                        ));
                    }
                }
            }
            Self::Http(_) => {}
            Self::Mixed(m) => {
                if m.protocols.is_empty() {
                    return Err(format!(
                        "listener `{}`: mixed protocols must not be empty",
                        m.name
                    ));
                }
                let mut seen = std::collections::HashSet::new();
                for p in &m.protocols {
                    if !seen.insert(*p) {
                        return Err(format!(
                            "listener `{}`: duplicate protocol `{}`",
                            m.name,
                            mixed_protocol_name(*p)
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

const fn protocol_name(p: SocksProtocol) -> &'static str {
    match p {
        SocksProtocol::Socks4a => "socks4a",
        SocksProtocol::Socks5 => "socks5",
    }
}

const fn mixed_protocol_name(p: InboundProtocol) -> &'static str {
    match p {
        InboundProtocol::Socks4a => "socks4a",
        InboundProtocol::Socks5 => "socks5",
        InboundProtocol::Http => "http",
    }
}

impl From<ListenerConfig> for domain::ListenerConfig {
    fn from(value: ListenerConfig) -> Self {
        match value {
            ListenerConfig::Socks(s) => Self {
                name: s.name,
                listen: s.listen,
                protocols: s
                    .protocols
                    .into_iter()
                    .map(|p| match p {
                        SocksProtocol::Socks4a => domain::InboundProtocol::Socks4a,
                        SocksProtocol::Socks5 => domain::InboundProtocol::Socks5,
                    })
                    .collect(),
            },
            ListenerConfig::Http(h) => Self {
                name: h.name,
                listen: h.listen,
                protocols: vec![domain::InboundProtocol::Http],
            },
            ListenerConfig::Mixed(m) => Self {
                name: m.name,
                listen: m.listen,
                protocols: m
                    .protocols
                    .into_iter()
                    .map(|p| match p {
                        InboundProtocol::Socks4a => domain::InboundProtocol::Socks4a,
                        InboundProtocol::Socks5 => domain::InboundProtocol::Socks5,
                        InboundProtocol::Http => domain::InboundProtocol::Http,
                    })
                    .collect(),
            },
        }
    }
}
