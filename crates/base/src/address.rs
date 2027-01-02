use std::{
    borrow::Cow,
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6},
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use snafu::{ResultExt, Snafu};

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum HostAddress {
    Socket(SocketAddr),
    DomainName { host: String, port: u16 },
}

impl PartialEq<(String, u16)> for HostAddress {
    fn eq(&self, other: &(String, u16)) -> bool {
        match self {
            Self::DomainName { host, port } => host == &other.0 && port == &other.1,
            Self::Socket(_) => false,
        }
    }
}

impl PartialEq<SocketAddr> for HostAddress {
    fn eq(&self, other: &SocketAddr) -> bool {
        match self {
            Self::Socket(addr) => addr == other,
            Self::DomainName { .. } => false,
        }
    }
}

impl HostAddress {
    #[inline]
    #[must_use]
    pub fn new(host: &str, port: u16) -> Self {
        host.parse().map_or_else(
            |_| Self::DomainName { host: host.to_owned(), port },
            |ip| Self::Socket(SocketAddr::new(ip, port)),
        )
    }

    /// Normalizes an IP-literal domain name into a socket address.
    #[inline]
    pub fn normalize_ip(&mut self) {
        if let Self::DomainName { host, port } = self
            && let Ok(ip) = host.parse()
        {
            *self = Self::Socket(SocketAddr::new(ip, *port));
        }
    }

    #[inline]
    #[must_use]
    pub fn host(&self) -> Cow<'_, str> {
        match self {
            Self::Socket(socket) => Cow::Owned(socket.ip().to_string()),
            Self::DomainName { host, .. } => Cow::Borrowed(host),
        }
    }

    #[inline]
    #[must_use]
    pub const fn port(&self) -> u16 {
        match self {
            Self::Socket(socket) => socket.port(),
            Self::DomainName { port, .. } => *port,
        }
    }

    #[inline]
    pub const fn set_port(&mut self, port: u16) {
        match self {
            Self::Socket(socket) => {
                socket.set_port(port);
            }
            Self::DomainName { port: self_port, .. } => {
                *self_port = port;
            }
        }
    }

    #[inline]
    #[must_use]
    pub fn empty_ipv4() -> Self { Self::Socket(SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), 0)) }

    #[inline]
    #[must_use]
    pub fn empty_ipv6() -> Self { Self::Socket(SocketAddr::new(Ipv6Addr::UNSPECIFIED.into(), 0)) }

    #[inline]
    #[must_use]
    pub const fn empty_domain() -> Self { Self::DomainName { host: String::new(), port: 0 } }
}

impl From<SocketAddr> for HostAddress {
    fn from(addr: SocketAddr) -> Self { Self::Socket(addr) }
}

impl From<SocketAddrV4> for HostAddress {
    fn from(addr: SocketAddrV4) -> Self { Self::Socket(SocketAddr::V4(addr)) }
}

impl From<SocketAddrV6> for HostAddress {
    fn from(addr: SocketAddrV6) -> Self { Self::Socket(SocketAddr::V6(addr)) }
}

impl FromStr for HostAddress {
    type Err = HostAddressError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Ok(addr) = s.parse::<SocketAddr>() {
            return Ok(Self::Socket(addr));
        }

        let (host, port) = s
            .rsplit_once(':')
            .ok_or_else(|| HostAddressError::InvalidFormat { addr: s.to_owned() })?;
        if host.is_empty() {
            return Err(HostAddressError::InvalidFormat { addr: s.to_owned() });
        }

        let port = port.parse().context(ParsePortNumberSnafu)?;

        let host = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(Self::Socket(SocketAddr::new(ip, port)));
        }

        Ok(Self::DomainName { host: host.to_owned(), port })
    }
}

impl fmt::Display for HostAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socket(ip) => ip.fmt(f),
            Self::DomainName { host, port } => write!(f, "{host}:{port}"),
        }
    }
}

#[derive(Debug, Snafu)]
pub enum HostAddressError {
    #[snafu(display("Could not parse port number, error: {source}"))]
    ParsePortNumber { source: std::num::ParseIntError },

    #[snafu(display("Invalid host address format: {addr}"))]
    InvalidFormat { addr: String },
}
