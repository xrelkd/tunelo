use std::path::PathBuf;

use snafu::Snafu;
use tunelo_base::HostAddress;
use tunelo_client as client;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub enum Error {
    #[snafu(display("Could not open file {}, error: {}", file_path.display(), source))]
    OpenFile { file_path: PathBuf, source: std::io::Error },

    #[snafu(display("Could not connect remote server {}, error: {}", host, source))]
    ConnectRemoteServer { host: HostAddress, source: std::io::Error },

    #[snafu(display("Could not connect remote server {host} within {timeout_ms}ms"))]
    ConnectRemoteServerTimeout { host: HostAddress, timeout_ms: u64 },

    #[snafu(display("Could not connect proxy server, error: {}", source))]
    ConnectProxyServer { source: client::Error },

    #[snafu(display("Could not resolve domain name: {}", domain_name))]
    ResolveDomainName { domain_name: String },

    #[snafu(display("Connect to forbidden hosts: {:?}", hosts))]
    ConnectForbiddenHosts { hosts: Vec<HostAddress> },

    #[snafu(display("Could not initialize hickory resolver, error: {}", source))]
    InitializeHickoryResolver { source: Box<hickory_resolver::net::NetError> },

    #[snafu(display("Could not resolve domain name via hickory resolver, error: {}", source))]
    LookupHickoryResolver { source: Box<hickory_resolver::net::NetError> },

    #[snafu(display("Relay I/O error: {source}"))]
    RelayIo { source: std::io::Error },

    #[snafu(display("Relay idle timeout after {timeout_ms}ms"))]
    RelayIdleTimeout { timeout_ms: u64 },
}
