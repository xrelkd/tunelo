use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use tokio::{io::AsyncWriteExt as _, sync::Mutex};
use tunelo_filter::{AclFilter, AclMatcher, AclRule, FilterAction, SimpleFilter};
use tunelo_transport::{HickoryResolver, Transport};

use super::{Handler, HandlerBuilder};
use crate::{authentication::AuthenticationManager, config::InboundProtocol, inbound};

fn test_handler(protocols: &[InboundProtocol]) -> Handler<tokio::net::TcpStream> {
    test_handler_with_acl(protocols, AclFilter::allow_all())
}

fn test_handler_with_acl(
    protocols: &[InboundProtocol],
    client_acl: AclFilter,
) -> Handler<tokio::net::TcpStream> {
    let resolver = Arc::new(HickoryResolver::new_default().expect("resolver"));
    let filter = Arc::new(SimpleFilter::deny_list());
    let transport = Arc::new(Transport::direct(resolver, filter));
    let auth = Arc::new(Mutex::new(AuthenticationManager::new()));
    HandlerBuilder {
        listener_name: "test".to_owned(),
        protocols: protocols.to_vec(),
        transport,
        authentication_manager: auth,
        client_acl,
        destination_acl: AclFilter::allow_all(),
    }
    .build()
}

#[tokio::test]
async fn rejects_unknown_protocol_byte() {
    let handler = test_handler(&[InboundProtocol::Http, InboundProtocol::Socks5]);
    let (mut client, server) = tokio::io::duplex(64);
    client.write_all(&[0x00]).await.unwrap();
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::UnsupportedProtocol { byte: 0x00, .. }));
}

#[tokio::test]
async fn rejects_disabled_socks5_when_only_http_enabled() {
    let handler = test_handler(&[InboundProtocol::Http]);
    let (mut client, server) = tokio::io::duplex(64);
    client.write_all(&[0x05]).await.unwrap();
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::ProtocolNotEnabled { protocol: "socks5", .. }));
}

#[tokio::test]
async fn rejects_disabled_http_when_only_socks_enabled() {
    let handler = test_handler(&[InboundProtocol::Socks5]);
    let (mut client, server) = tokio::io::duplex(64);
    client.write_all(b"GET ").await.unwrap();
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::ProtocolNotEnabled { protocol: "http", .. }));
}

#[tokio::test]
async fn rejects_empty_connection() {
    let handler = test_handler(&[InboundProtocol::Http]);
    let (client, server) = tokio::io::duplex(64);
    drop(client);
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::EmptyConnection { .. }));
}

#[tokio::test]
async fn rejects_disabled_socks4a_when_only_http_enabled() {
    let handler = test_handler(&[InboundProtocol::Http]);
    let (mut client, server) = tokio::io::duplex(64);
    client.write_all(&[0x04]).await.unwrap();
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::ProtocolNotEnabled { protocol: "socks4a", .. }));
}

#[tokio::test]
async fn routes_socks5_byte_to_socks_handler_when_enabled() {
    let handler =
        test_handler(&[InboundProtocol::Socks4a, InboundProtocol::Socks5, InboundProtocol::Http]);
    let (mut client, server) = tokio::io::duplex(64);
    // Version byte only; socks5 handler should take over and fail on incomplete
    // handshake.
    client.write_all(&[0x05]).await.unwrap();
    drop(client);
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::Socks { .. }));
}

#[tokio::test]
async fn routes_http_to_http_handler_when_enabled() {
    let handler =
        test_handler(&[InboundProtocol::Socks4a, InboundProtocol::Socks5, InboundProtocol::Http]);
    let (mut client, server) = tokio::io::duplex(512);
    // Complete HTTP request; dispatcher should route to HTTP handler.
    // Upstream connect will fail fast (closed local port), proving HTTP path
    // was selected.
    client
        .write_all(b"GET http://127.0.0.1:1/ HTTP/1.1\r\nHost: 127.0.0.1:1\r\n\r\n")
        .await
        .unwrap();
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::Http { .. }));
}

#[tokio::test]
async fn http_incomplete_request_eof_returns_http_error() {
    let handler = test_handler(&[InboundProtocol::Http]);
    let (mut client, server) = tokio::io::duplex(64);
    client.write_all(b"G").await.unwrap();
    drop(client);
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::Http { .. }));
}

#[tokio::test]
async fn rejects_client_denied_by_acl_before_protocol_detection() {
    let acl = AclFilter::new(
        FilterAction::Deny,
        vec![AclRule::new(FilterAction::Allow, AclMatcher::parse_client("127.0.0.1").unwrap())],
    );
    let handler = test_handler_with_acl(&[InboundProtocol::Http], acl);
    let (_client, server) = tokio::io::duplex(64);
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 1234))
        .await
        .unwrap_err();
    assert!(matches!(err, inbound::Error::ClientDenied { .. }));
}

#[tokio::test]
async fn allows_client_permitted_by_acl() {
    let acl = AclFilter::new(
        FilterAction::Deny,
        vec![AclRule::new(FilterAction::Allow, AclMatcher::parse_client("127.0.0.1").unwrap())],
    );
    let handler = test_handler_with_acl(&[InboundProtocol::Http], acl);
    let (mut client, server) = tokio::io::duplex(64);
    client.write_all(&[0x00]).await.unwrap();
    let err = handler
        .handle(server, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1234))
        .await
        .unwrap_err();
    // Reached protocol detection (not denied by ACL).
    assert!(matches!(err, inbound::Error::UnsupportedProtocol { byte: 0x00, .. }));
}
