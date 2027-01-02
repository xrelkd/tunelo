use std::fmt;

/// Inbound proxy protocol accepted by a listener.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum InboundProtocol {
    Socks4a,
    Socks5,
    Http,
}

impl InboundProtocol {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Socks4a => "socks4a",
            Self::Socks5 => "socks5",
            Self::Http => "http",
        }
    }
}

impl fmt::Display for InboundProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
}
