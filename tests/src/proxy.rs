use std::{net::SocketAddr, time::Duration};

use tokio::task::JoinHandle;
use tunelo_base::ProxyEndpoint;
use tunelo_server::{
    config::{
        AclConfig, InboundProtocol, LimitsConfig, ListenerAuthConfig, ListenerConfig, ServerConfig,
        ShutdownConfig, TimeoutsConfig,
    },
    engine::ServerBuilder,
};

pub struct RunningProxyServer {
    handle: tunelo_server::engine::ServerHandle,
    join: JoinHandle<()>,
}

impl RunningProxyServer {
    /// Starts a proxy server with the given config.
    ///
    /// # Panics
    ///
    /// Panics if the server cannot be built.
    #[must_use]
    pub fn start(config: ServerConfig) -> Self {
        let server = ServerBuilder::new(config).build().expect("build server");
        let handle = server.handle().clone();
        let join = tokio::spawn(async move {
            drop(server.run().await);
        });
        Self { handle, join }
    }

    /// Starts a direct proxy server, retrying if the reserved port is taken.
    ///
    /// Returns the running server and the bound port.
    ///
    /// # Panics
    ///
    /// Panics if the server cannot be started after retries.
    pub fn start_direct_with_retry(
        name: &str,
        make_listener: fn(&str, u16) -> ListenerConfig,
    ) -> (Self, u16) {
        for _ in 0..20 {
            let port = crate::net::reserve_port();
            let config = direct_server_config(make_listener(name, port));
            if let Ok(server) = ServerBuilder::new(config).build() {
                let handle = server.handle().clone();
                let join = tokio::spawn(async move {
                    drop(server.run().await);
                });
                return (Self { handle, join }, port);
            }
        }
        panic!("failed to start proxy server after retries");
    }

    /// Starts a server from a config factory that takes freshly reserved ports.
    ///
    /// # Panics
    ///
    /// Panics if the server cannot be started after retries.
    pub fn start_with_retry<T>(make: impl Fn() -> (ServerConfig, T)) -> (Self, T) {
        for _ in 0..20 {
            let (config, value) = make();
            if let Ok(server) = ServerBuilder::new(config).build() {
                let handle = server.handle().clone();
                let join = tokio::spawn(async move {
                    drop(server.run().await);
                });
                return (Self { handle, join }, value);
            }
        }
        panic!("failed to start proxy server after retries");
    }

    pub async fn shutdown(self) {
        self.handle.shutdown();
        drop(tokio::time::timeout(Duration::from_secs(5), self.join).await);
    }
}

#[must_use]
pub fn socks5_listener(name: &str, port: u16) -> ListenerConfig {
    ListenerConfig {
        name: name.to_owned(),
        listen: SocketAddr::from(([127, 0, 0, 1], port)),
        protocols: vec![InboundProtocol::Socks5],
        auth: ListenerAuthConfig::disabled(),
    }
}

#[must_use]
pub fn http_listener(name: &str, port: u16) -> ListenerConfig {
    ListenerConfig {
        name: name.to_owned(),
        listen: SocketAddr::from(([127, 0, 0, 1], port)),
        protocols: vec![InboundProtocol::Http],
        auth: ListenerAuthConfig::disabled(),
    }
}

#[must_use]
pub fn mixed_listener(name: &str, port: u16) -> ListenerConfig {
    ListenerConfig {
        name: name.to_owned(),
        listen: SocketAddr::from(([127, 0, 0, 1], port)),
        protocols: vec![InboundProtocol::Socks4a, InboundProtocol::Socks5, InboundProtocol::Http],
        auth: ListenerAuthConfig::disabled(),
    }
}

#[must_use]
pub fn direct_server_config(listener: ListenerConfig) -> ServerConfig {
    ServerConfig {
        shutdown: ShutdownConfig { drain_timeout: Duration::from_secs(2) },
        listeners: vec![listener],
        upstream: None,
        limits: LimitsConfig::default(),
        timeouts: TimeoutsConfig::default(),
        acl: AclConfig::default(),
    }
}

#[must_use]
pub fn socks5_endpoint(port: u16) -> ProxyEndpoint {
    ProxyEndpoint::Socks5 { host: "127.0.0.1".to_owned(), port, username: None, password: None }
}

#[must_use]
pub fn http_endpoint(port: u16) -> ProxyEndpoint {
    ProxyEndpoint::HttpTunnel {
        host: "127.0.0.1".to_owned(),
        port,
        user_agent: None,
        username: None,
        password: None,
    }
}
