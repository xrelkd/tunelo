use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use tokio::{io::AsyncWriteExt as _, sync::Mutex};
use tunelo_filter::SimpleFilter;
use tunelo_transport::{HickoryResolver, Transport};

use super::Handler;
use crate::{authentication::AuthenticationManager, config::InboundProtocol, inbound};

fn test_handler(protocols: &[InboundProtocol]) -> Handler<tokio::net::TcpStream> {
    let resolver = Arc::new(HickoryResolver::new_default().expect("resolver"));
    let filter = Arc::new(SimpleFilter::deny_list());
    let transport = Arc::new(Transport::direct(resolver, filter));
    let auth = Arc::new(Mutex::new(AuthenticationManager::new()));
    Handler::new("test", protocols, transport, auth)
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
