use std::{
    collections::HashSet,
    fmt,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    str::FromStr,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tunelo_base::common::ProxyHost;

pub use crate::error::Error;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Config {
    #[serde(default)]
    pub proxy_servers: HashSet<ProxyServer>,

    pub socks_server: Option<SocksServer>,
    pub http_server: Option<HttpServer>,

    /// Upstream proxy chain used for outbound connections.
    /// When empty, Tunelo connects directly.
    #[serde(default)]
    pub upstream: Vec<ProxyHost>,
}

impl Config {
    impl_config_load!(Config);

    pub fn enable_socks(&self) -> bool {
        self.proxy_servers.contains(&ProxyServer::Socks) && self.socks_server.is_some()
    }

    pub fn enable_http(&self) -> bool {
        self.proxy_servers.contains(&ProxyServer::Http) && self.http_server.is_some()
    }
}

impl Default for Config {
    fn default() -> Self {
        let proxy_servers = [ProxyServer::Http, ProxyServer::Socks].into_iter().collect();

        Self {
            proxy_servers,
            socks_server: Some(SocksServer::default()),
            http_server: Some(HttpServer::default()),
            upstream: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProxyServer {
    Socks,
    Http,
}

impl FromStr for ProxyServer {
    type Err = Error;

    fn from_str(server: &str) -> Result<Self, Self::Err> {
        match server.to_lowercase().as_ref() {
            "socks" => Ok(Self::Socks),
            "http" => Ok(Self::Http),
            _ => Err(Error::InvalidProxyServer { server: server.to_owned() }),
        }
    }
}

impl fmt::Display for ProxyServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socks => f.write_str("socks"),
            Self::Http => f.write_str("http"),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Config struct has multiple boolean flags for clarity"
)]
pub struct SocksServer {
    tcp_ip: IpAddr,
    tcp_port: u16,

    udp_ip: IpAddr,
    udp_ports: Vec<u16>,

    enable_socks4a: bool,
    enable_socks5: bool,

    enable_tcp_connect: bool,
    enable_tcp_bind: bool,
    enable_udp_associate: bool,

    connection_timeout: u64,
    tcp_keepalive: u64,
    udp_cache_expiry_duration: u64,
}

impl Default for SocksServer {
    fn default() -> Self {
        Self {
            tcp_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            tcp_port: 3128,

            udp_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            udp_ports: vec![3129],

            enable_socks4a: true,
            enable_socks5: true,

            enable_tcp_connect: true,
            enable_tcp_bind: false,
            enable_udp_associate: false,

            connection_timeout: 20,
            tcp_keepalive: 5,
            udp_cache_expiry_duration: 30,
        }
    }
}

impl From<SocksServer> for tunelo_server::server::socks::ServerOptions {
    fn from(val: SocksServer) -> Self {
        use tunelo_protocol::socks::{SocksCommand, SocksVersion};

        let listen_address = val.tcp_ip;
        let listen_port = val.tcp_port;
        let udp_ports: HashSet<_> = val.udp_ports.into_iter().collect();

        let supported_versions = {
            let mut versions = HashSet::new();
            if val.enable_socks4a {
                let _unused = versions.insert(SocksVersion::V4);
            }
            if val.enable_socks5 {
                let _unused = versions.insert(SocksVersion::V5);
            }
            versions
        };

        let supported_commands = {
            let mut commands = HashSet::new();
            if val.enable_tcp_connect {
                let _unused = commands.insert(SocksCommand::TcpConnect);
            }

            match (val.enable_udp_associate, udp_ports.is_empty()) {
                (true, true) | (false, _) => {}
                (true, false) => {
                    let _unused = commands.insert(SocksCommand::UdpAssociate);
                }
            }

            if val.enable_tcp_bind {
                let _unused = commands.insert(SocksCommand::TcpBind);
            }

            commands
        };

        Self {
            listen_address,
            listen_port,
            udp_ports,

            supported_versions,
            supported_commands,

            udp_cache_expiry_duration: Duration::from_secs(val.udp_cache_expiry_duration),
            connection_timeout: Duration::from_secs(val.connection_timeout),
            tcp_keepalive: Duration::from_secs(val.tcp_keepalive),
        }
    }
}

impl SocksServer {
    pub const fn listen_socket(&self) -> SocketAddr { SocketAddr::new(self.tcp_ip, self.tcp_port) }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HttpServer {
    host: IpAddr,
    port: u16,
}

impl Default for HttpServer {
    fn default() -> Self { Self { host: IpAddr::V4(Ipv4Addr::LOCALHOST), port: 8080 } }
}

impl From<HttpServer> for tunelo_server::server::http::ServerOptions {
    fn from(val: HttpServer) -> Self {
        let listen_address = val.host;
        let listen_port = val.port;
        Self { listen_address, listen_port }
    }
}

impl HttpServer {
    pub const fn listen_socket(&self) -> SocketAddr { SocketAddr::new(self.host, self.port) }
}

#[expect(dead_code, reason = "Placeholder for future authentication method implementation")]
#[expect(clippy::empty_enums, reason = "Placeholder enum for future authentication methods")]
#[derive(Clone, Copy, Debug)]
pub enum AuthenticationMethod {}

impl fmt::Display for AuthenticationMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_load() -> Result<(), Box<dyn std::error::Error>> {
        let toml = r#"
proxy_servers = ["socks", "http"]

[socks_server]
tcp_ip = "127.0.0.1"
tcp_port = 3128

udp_ip = "127.0.0.1"
udp_ports = [10001, 10002, 10003]

enable_socks4a = true
enable_socks5 = true

enable_tcp_connect = true
enable_tcp_bind = false
enable_udp_associate = true

connection_timeout = 10
tcp_keepalive = 10
udp_cache_expiry_duration = 10

[http_server]
host = "127.0.0.1"
port = 8118
"#;

        let config = Config {
            proxy_servers: vec![ProxyServer::Http, ProxyServer::Socks].into_iter().collect(),
            socks_server: Some(SocksServer {
                tcp_ip: "127.0.0.1".parse().unwrap(),
                tcp_port: 3128,

                udp_ip: "127.0.0.1".parse().unwrap(),
                udp_ports: vec![10001, 10002, 10003],

                enable_socks4a: true,
                enable_socks5: true,

                enable_tcp_connect: true,
                enable_tcp_bind: false,
                enable_udp_associate: true,

                connection_timeout: 10,
                tcp_keepalive: 10,
                udp_cache_expiry_duration: 10,
            }),
            http_server: Some(HttpServer { host: "127.0.0.1".parse().unwrap(), port: 8118 }),
            upstream: Vec::new(),
        };

        assert_eq!(Config::from_toml(toml)?, config);
        Ok(())
    }
}
