use snafu::Snafu;
use tunelo_protocol::socks::{Error as SocksError, v5::Method as SocksV5Method};

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub enum HandshakeError {
    #[snafu(display("Could not read stream, error: {source}"))]
    ReadStream { source: std::io::Error },

    #[snafu(display("Could not write stream, error: {source}"))]
    WriteStream { source: std::io::Error },

    #[snafu(display("Error occurred while shutting down stream, error: {source}"))]
    ShutdownStream { source: std::io::Error },

    #[snafu(display("Could not parse SOCKS4 reply, error: {source}"))]
    ParseSocks4Reply { source: SocksError },

    #[snafu(display("Could not parse SOCKS5 reply, error: {source}"))]
    ParseSocks5Reply { source: SocksError },

    #[snafu(display("Could not build SOCKS5 request, error: {source}"))]
    BuildSocks5Request { source: SocksError },

    #[snafu(display("Could not parse HTTP response, error: {source}"))]
    ParseHttpResponse { source: httparse::Error },

    #[snafu(display("Host is unreachable"))]
    HostUnreachable,

    #[snafu(display("Remote proxy rejected our request"))]
    ProxyRejected,

    #[snafu(display("SOCKS5 authentication failed"))]
    AuthenticationFailed,

    #[snafu(display("Unsupported SOCKS5 authentication method: {method}"))]
    UnsupportedSocksMethod { method: SocksV5Method },

    #[snafu(display("Invalid SOCKS4a user id"))]
    InvalidSocks4aId,

    #[snafu(display("No HTTP response status code"))]
    NoHttpResponseCode,

    #[snafu(display("HTTP CONNECT was rejected with status code {status_code}"))]
    HttpConnectRejected { status_code: u16 },

    #[snafu(display("HTTP response is too large"))]
    HttpResponseTooLarge,

    #[snafu(display("Could not build HTTP request, error: {source}"))]
    BuildHttpRequest { source: std::fmt::Error },
}
