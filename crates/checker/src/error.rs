use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum CheckError {
    #[snafu(display("No targets provided"))]
    NoTargets,

    #[snafu(display("No probes provided"))]
    NoProbes,

    #[snafu(display("Checker stopped"))]
    Stopped,
}

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub enum ProbeError {
    #[snafu(display("Could not connect proxy: {source}"))]
    ProxyConnect { source: tunelo_client::Error },

    #[snafu(display("Could not shutdown connection: {source}"))]
    Shutdown { source: std::io::Error },

    #[snafu(display("No host in URL"))]
    MissingHost,

    #[snafu(display("No port in URL"))]
    MissingPort,

    #[snafu(display("Unsupported URL scheme: {scheme}"))]
    UnsupportedScheme { scheme: String },

    #[snafu(display("Invalid DNS name `{dns_name}`: {source}"))]
    InvalidDnsName { dns_name: String, source: rustls_pki_types::InvalidDnsNameError },

    #[snafu(display("Could not initialize TLS stream: {source}"))]
    Tls { source: std::io::Error },

    #[snafu(display("Could not write HTTP request: {source}"))]
    WriteHttpRequest { source: std::io::Error },

    #[snafu(display("Could not read HTTP response: {source}"))]
    ReadHttpResponse { source: std::io::Error },

    #[snafu(display("Could not parse HTTP response: {source}"))]
    ParseHttpResponse { source: httparse::Error },

    #[snafu(display("Incomplete HTTP response"))]
    IncompleteHttpResponse,

    #[snafu(display("Missing HTTP status code"))]
    MissingHttpStatusCode,

    #[snafu(display("Unexpected HTTP status: expected {expected}, got {actual}"))]
    UnexpectedHttpStatus { expected: u16, actual: u16 },

    #[snafu(display("Probe timed out"))]
    Timeout,
}
