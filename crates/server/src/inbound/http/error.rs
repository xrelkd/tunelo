use snafu::Snafu;
use tunelo_base::HostAddress;
use tunelo_transport as transport;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub enum Error {
    #[snafu(display("Could not read buffer, error: {}", source))]
    ReadBuf { source: std::io::Error },

    #[snafu(display("Could not write stream error: {}", source))]
    WriteStream { source: std::io::Error },

    #[snafu(display("Error occurred while shutting down TCP stream, error: {}", source))]
    Shutdown { source: std::io::Error },

    #[snafu(display("HTTP request is too large"))]
    RequestTooLarge,

    #[snafu(display("Unexpected EOF while reading HTTP request"))]
    UnexpectedEof,

    #[snafu(display("Error occurred while relaying stream, error: {}", source))]
    RelayStream { source: transport::Error },

    #[snafu(display("Could not establish connection with {host}, error: {source}"))]
    ConnectRemoteHost { host: HostAddress, source: Box<transport::Error> },

    #[snafu(display("Destination {host} denied by destination filter"))]
    DestinationDenied { host: HostAddress },

    #[snafu(display("Could not parse HTTP request: {source}"))]
    ParseRequest { source: tunelo_protocol::http::Error },

    #[snafu(display("No host is provided"))]
    NoHostProvided,

    #[snafu(display("Proxy authentication required"))]
    AuthenticationRequired,
}
