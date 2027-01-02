#[cfg(test)]
mod tests;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tunelo_base::HostAddress;

use crate::{FilterAction, HostFilter};

/// A single ordered ACL rule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AclRule {
    action: FilterAction,
    matcher: AclMatcher,
}

impl AclRule {
    #[must_use]
    pub const fn new(action: FilterAction, matcher: AclMatcher) -> Self { Self { action, matcher } }

    #[must_use]
    pub const fn action(&self) -> FilterAction { self.action }

    #[must_use]
    pub const fn matcher(&self) -> &AclMatcher { &self.matcher }
}

/// Matcher for ACL rules.
///
/// Domain matching is ASCII case-insensitive. Wildcard domains use the form
/// `*.example.com` and match both `example.com` and any subdomain of
/// `example.com`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AclMatcher {
    /// Matches an exact IP address.
    Ip(IpAddr),
    /// Matches an IP network in CIDR notation.
    Cidr(IpCidr),
    /// Matches an exact socket address (IP + port).
    Socket(SocketAddr),
    /// Matches an exact domain name.
    Domain(String),
    /// Matches a domain and its subdomains (`*.suffix` / apex+subdomains).
    DomainWildcard(String),
    /// Matches any destination/client port.
    Port(u16),
}

impl AclMatcher {
    /// Parses a destination matcher from a string.
    ///
    /// Supported forms:
    /// - CIDR: `127.0.0.0/8`, `::1/128`
    /// - IP: `127.0.0.1`, `::1`
    /// - socket: `127.0.0.1:8080`, `[::1]:8080`
    /// - port: `port:22`
    /// - wildcard domain: `*.internal.example`
    /// - exact domain/hostname: `localhost`, `example.com`
    ///
    /// # Errors
    ///
    /// Returns an error when the value cannot be parsed as a supported matcher.
    pub fn parse_destination(value: &str) -> Result<Self, String> { parse_matcher(value, true) }

    /// Parses a client matcher from a string.
    ///
    /// Supported forms:
    /// - CIDR: `192.168.1.0/24`, `::1/128`
    /// - IP: `127.0.0.1`, `::1`
    ///
    /// # Errors
    ///
    /// Returns an error when the value is not an IP/CIDR client matcher.
    pub fn parse_client(value: &str) -> Result<Self, String> {
        let matcher = parse_matcher(value, false)?;
        match matcher {
            Self::Ip(_) | Self::Cidr(_) => Ok(matcher),
            Self::Socket(_) | Self::Domain(_) | Self::DomainWildcard(_) | Self::Port(_) => {
                Err(format!(
                    "invalid client ACL matcher `{value}`: only IP addresses and CIDR ranges are \
                     allowed"
                ))
            }
        }
    }

    fn matches_ip(&self, ip: IpAddr) -> bool {
        match self {
            Self::Ip(expected) => *expected == ip,
            Self::Cidr(net) => net.contains(ip),
            Self::Socket(_) | Self::Domain(_) | Self::DomainWildcard(_) | Self::Port(_) => false,
        }
    }

    fn matches_socket(&self, socket: SocketAddr) -> bool {
        match self {
            Self::Ip(expected) => *expected == socket.ip(),
            Self::Cidr(net) => net.contains(socket.ip()),
            Self::Socket(expected) => *expected == socket,
            Self::Port(port) => *port == socket.port(),
            Self::Domain(_) | Self::DomainWildcard(_) => false,
        }
    }

    fn matches_host(&self, host: &str, port: u16) -> bool {
        let host = normalize_domain(host);
        match self {
            Self::Domain(expected) => expected == &host,
            Self::DomainWildcard(suffix) => {
                host == *suffix || host.ends_with(&format!(".{suffix}"))
            }
            Self::Port(expected) => *expected == port,
            Self::Ip(_) | Self::Cidr(_) | Self::Socket(_) => false,
        }
    }

    fn matches_hostname(&self, hostname: &str) -> bool {
        let host = normalize_domain(hostname);
        match self {
            Self::Domain(expected) => expected == &host,
            Self::DomainWildcard(suffix) => {
                host == *suffix || host.ends_with(&format!(".{suffix}"))
            }
            Self::Ip(_) | Self::Cidr(_) | Self::Socket(_) | Self::Port(_) => false,
        }
    }

    const fn matches_port(&self, port: u16) -> bool {
        matches!(self, Self::Port(expected) if *expected == port)
    }

    fn matches_host_address(&self, addr: &HostAddress) -> bool {
        match addr {
            HostAddress::Socket(socket) => self.matches_socket(*socket),
            HostAddress::DomainName { host, port } => self.matches_host(host, *port),
        }
    }
}

fn parse_matcher(value: &str, allow_destination_only: bool) -> Result<AclMatcher, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("ACL matcher must not be empty".to_owned());
    }

    if let Some(port) = value.strip_prefix("port:") {
        if !allow_destination_only {
            return Err(format!(
                "invalid client ACL matcher `{value}`: port rules are not allowed"
            ));
        }
        let port = port
            .parse::<u16>()
            .map_err(|_| format!("invalid port matcher `{value}`: expected `port:<u16>`"))?;
        return Ok(AclMatcher::Port(port));
    }

    if let Ok(net) = value.parse::<IpCidr>() {
        return Ok(AclMatcher::Cidr(net));
    }

    if let Ok(ip) = value.parse::<IpAddr>() {
        return Ok(AclMatcher::Ip(ip));
    }

    if allow_destination_only {
        if let Ok(socket) = value.parse::<SocketAddr>() {
            return Ok(AclMatcher::Socket(socket));
        }

        if let Some(suffix) = value.strip_prefix("*.") {
            let suffix = normalize_domain(suffix);
            if suffix.is_empty() {
                return Err(format!("invalid wildcard domain matcher `{value}`"));
            }
            validate_domain_like(&suffix, value)?;
            return Ok(AclMatcher::DomainWildcard(suffix));
        }

        let domain = normalize_domain(value);
        validate_domain_like(&domain, value)?;
        return Ok(AclMatcher::Domain(domain));
    }

    Err(format!("invalid client ACL matcher `{value}`: expected an IP address or CIDR range"))
}

fn normalize_domain(value: &str) -> String {
    value.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn validate_domain_like(domain: &str, original: &str) -> Result<(), String> {
    if domain.is_empty()
        || domain.contains('/')
        || domain.contains(':')
        || domain.chars().any(char::is_whitespace)
    {
        return Err(format!("invalid domain matcher `{original}`"));
    }
    Ok(())
}

/// Ordered ACL filter with a default action.
///
/// Rules are evaluated in order; the first matching rule determines the action.
/// If no rule matches, `default_action` is used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AclFilter {
    rules: Vec<AclRule>,
    default_action: FilterAction,
}

impl AclFilter {
    #[must_use]
    pub const fn new(default_action: FilterAction, rules: Vec<AclRule>) -> Self {
        Self { rules, default_action }
    }

    #[must_use]
    pub const fn allow_all() -> Self {
        Self { rules: Vec::new(), default_action: FilterAction::Allow }
    }

    #[must_use]
    pub const fn deny_all() -> Self {
        Self { rules: Vec::new(), default_action: FilterAction::Deny }
    }

    #[must_use]
    pub const fn default_action(&self) -> FilterAction { self.default_action }

    #[must_use]
    pub fn rules(&self) -> &[AclRule] { &self.rules }

    #[must_use]
    pub fn check_client_ip(&self, ip: IpAddr) -> FilterAction {
        for rule in &self.rules {
            if rule.matcher.matches_ip(ip) {
                return rule.action;
            }
        }
        self.default_action
    }

    #[must_use]
    pub fn check_host_address(&self, addr: &HostAddress) -> FilterAction {
        for rule in &self.rules {
            if rule.matcher.matches_host_address(addr) {
                return rule.action;
            }
        }
        self.default_action
    }
}

impl HostFilter for AclFilter {
    fn filter_host_address(&self, addr: &HostAddress) -> FilterAction {
        self.check_host_address(addr)
    }

    fn filter_socket(&self, socket: &SocketAddr) -> FilterAction {
        for rule in &self.rules {
            if rule.matcher.matches_socket(*socket) {
                return rule.action;
            }
        }
        self.default_action
    }

    fn filter_host(&self, host: &str, port: u16) -> FilterAction {
        for rule in &self.rules {
            if rule.matcher.matches_host(host, port) {
                return rule.action;
            }
        }
        self.default_action
    }

    fn filter_hostname(&self, hostname: &str) -> FilterAction {
        for rule in &self.rules {
            if rule.matcher.matches_hostname(hostname) {
                return rule.action;
            }
        }
        self.default_action
    }

    fn filter_address(&self, addr: &IpAddr) -> FilterAction { self.check_client_ip(*addr) }

    fn filter_port(&self, port: u16) -> FilterAction {
        for rule in &self.rules {
            if rule.matcher.matches_port(port) {
                return rule.action;
            }
        }
        self.default_action
    }
}

/// An IPv4 or IPv6 CIDR network.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct IpCidr {
    network: IpAddr,
    prefix: u8,
}

impl IpCidr {
    /// Creates a new CIDR network.
    ///
    /// # Errors
    ///
    /// Returns an error when the prefix length is invalid for the IP family.
    pub const fn new(network: IpAddr, prefix: u8) -> Result<Self, &'static str> {
        match network {
            IpAddr::V4(_) if prefix > 32 => Err("IPv4 prefix must be <= 32"),
            IpAddr::V6(_) if prefix > 128 => Err("IPv6 prefix must be <= 128"),
            _ => Ok(Self { network, prefix }),
        }
    }

    #[must_use]
    pub const fn contains(self, ip: IpAddr) -> bool {
        match (self.network, ip) {
            (IpAddr::V4(network), IpAddr::V4(ip)) => ipv4_matches(network, ip, self.prefix),
            (IpAddr::V6(network), IpAddr::V6(ip)) => ipv6_matches(network, ip, self.prefix),
            (IpAddr::V4(_), IpAddr::V6(_)) | (IpAddr::V6(_), IpAddr::V4(_)) => false,
        }
    }
}

impl std::str::FromStr for IpCidr {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (addr, prefix) =
            s.split_once('/').ok_or_else(|| format!("invalid CIDR `{s}`: missing `/<prefix>`"))?;
        let network = addr
            .parse::<IpAddr>()
            .map_err(|_| format!("invalid CIDR `{s}`: invalid IP address"))?;
        let prefix = prefix
            .parse::<u8>()
            .map_err(|_| format!("invalid CIDR `{s}`: invalid prefix length"))?;
        Self::new(network, prefix).map_err(|e| format!("invalid CIDR `{s}`: {e}"))
    }
}

impl std::fmt::Display for IpCidr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.network, self.prefix)
    }
}

const fn ipv4_matches(network: Ipv4Addr, ip: Ipv4Addr, prefix: u8) -> bool {
    let net = u32::from_be_bytes(network.octets());
    let ip = u32::from_be_bytes(ip.octets());
    let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
    (net & mask) == (ip & mask)
}

const fn ipv6_matches(network: Ipv6Addr, ip: Ipv6Addr, prefix: u8) -> bool {
    let net = u128::from_be_bytes(network.octets());
    let ip = u128::from_be_bytes(ip.octets());
    let mask = if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) };
    (net & mask) == (ip & mask)
}
