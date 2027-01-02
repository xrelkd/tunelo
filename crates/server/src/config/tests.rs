use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use super::{InboundProtocol, ListenerConfig};

fn listener(protocols: Vec<InboundProtocol>) -> ListenerConfig {
    ListenerConfig {
        name: "test".to_owned(),
        listen: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1080),
        protocols,
        auth: super::ListenerAuthConfig::disabled(),
    }
}

#[test]
fn supports_flags_match_enabled_protocols() {
    let l = listener(vec![InboundProtocol::Socks5, InboundProtocol::Http]);
    assert!(!l.supports_socks4a());
    assert!(l.supports_socks5());
    assert!(l.supports_http());
    assert!(l.has_socks());
}

#[test]
fn has_socks_false_for_http_only() {
    let l = listener(vec![InboundProtocol::Http]);
    assert!(!l.supports_socks4a());
    assert!(!l.supports_socks5());
    assert!(l.supports_http());
    assert!(!l.has_socks());
}

#[test]
fn has_socks_true_for_socks4a_only() {
    let l = listener(vec![InboundProtocol::Socks4a]);
    assert!(l.supports_socks4a());
    assert!(!l.supports_socks5());
    assert!(!l.supports_http());
    assert!(l.has_socks());
}

#[test]
fn supports_all_protocols_for_mixed_listener() {
    let l =
        listener(vec![InboundProtocol::Socks4a, InboundProtocol::Socks5, InboundProtocol::Http]);
    assert!(l.supports_socks4a());
    assert!(l.supports_socks5());
    assert!(l.supports_http());
    assert!(l.has_socks());
}
