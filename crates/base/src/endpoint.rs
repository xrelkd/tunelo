use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use snafu::Snafu;
use url::Url;

use crate::HostAddress;

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ProxyEndpoint {
    Socks4a {
        host: String,
        port: u16,
        id: Option<String>,
    },
    Socks5 {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
    },
    HttpTunnel {
        host: String,
        port: u16,
        user_agent: Option<String>,
        username: Option<String>,
        password: Option<String>,
    },
}

impl ProxyEndpoint {
    #[must_use]
    pub fn host(&self) -> &str {
        match self {
            Self::HttpTunnel { host, .. }
            | Self::Socks4a { host, .. }
            | Self::Socks5 { host, .. } => host,
        }
    }

    #[must_use]
    pub const fn port(&self) -> u16 {
        match *self {
            Self::HttpTunnel { port, .. }
            | Self::Socks4a { port, .. }
            | Self::Socks5 { port, .. } => port,
        }
    }

    #[must_use]
    pub fn host_address(&self) -> HostAddress { HostAddress::new(self.host(), self.port()) }

    #[must_use]
    pub const fn proxy_type_str(&self) -> &str {
        match self {
            Self::Socks4a { .. } => "socks4a",
            Self::Socks5 { .. } => "socks5",
            Self::HttpTunnel { .. } => "http",
        }
    }
}

impl FromStr for ProxyEndpoint {
    type Err = ProxyEndpointError;

    fn from_str(url: &str) -> Result<Self, Self::Err> {
        let url = Url::parse(url)?;

        let host = url.host_str().ok_or(ProxyEndpointError::NoHostName)?.to_string();
        let port = url.port_or_known_default().ok_or(ProxyEndpointError::NoPortNumber)?;
        let username = (!url.username().is_empty()).then_some(url.username().to_string());
        let password = url.password().map(ToString::to_string);
        let endpoint = match url.scheme() {
            "socks4a" | "socks4" => Self::Socks4a { host, port, id: None },
            "socks5" => Self::Socks5 { host, port, username, password },
            "http" => Self::HttpTunnel { host, port, username, password, user_agent: None },
            scheme => return Err(ProxyEndpointError::InvalidScheme { scheme: scheme.to_string() }),
        };

        Ok(endpoint)
    }
}

impl fmt::Display for ProxyEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socks4a { host, port, .. } => write!(f, "socks4a://{host}:{port}"),
            Self::Socks5 { host, port, .. } => write!(f, "socks5://{host}:{port}"),
            Self::HttpTunnel { host, port, .. } => write!(f, "http://{host}:{port}"),
        }
    }
}

#[derive(Debug, Snafu)]
pub enum ProxyEndpointError {
    #[snafu(display("No host name"))]
    NoHostName,

    #[snafu(display("No port number"))]
    NoPortNumber,

    #[snafu(display("Could not parse URL, error: {source}"))]
    ParseUrlError { source: url::ParseError },

    #[snafu(display("Invalid scheme: {scheme}"))]
    InvalidScheme { scheme: String },
}

impl From<url::ParseError> for ProxyEndpointError {
    fn from(source: url::ParseError) -> Self { Self::ParseUrlError { source } }
}
