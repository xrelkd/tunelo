use snafu::Snafu;

use crate::handshake::HandshakeError;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub enum Error {
    #[snafu(display("Could not connect to proxy server, error: {source}"))]
    ConnectProxyServer { source: std::io::Error },

    #[snafu(display("Connection timed out"))]
    Timeout,

    #[snafu(display("Error occurred while shutting down connection, error: {source}"))]
    Shutdown { source: std::io::Error },

    #[snafu(display("Proxy handshake failed, error: {source}"))]
    Handshake { source: HandshakeError },
}

impl From<HandshakeError> for Error {
    fn from(source: HandshakeError) -> Self { Self::Handshake { source } }
}
