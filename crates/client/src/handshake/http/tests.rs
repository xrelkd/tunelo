use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::HostAddress;

use super::basic_auth;
use crate::handshake::Handshake;

#[test]
fn basic_auth_encodes_credentials() {
    assert_eq!(basic_auth("user", "password"), "dXNlcjpwYXNzd29yZA==");
    assert_eq!(basic_auth("aladdin", "opensesame"), "YWxhZGRpbjpvcGVuc2VzYW1l");
}

#[tokio::test]
async fn http_tunnel_sends_proxy_authorization_when_credentials_provided() {
    let (mut server, client) = tokio::io::duplex(1024);
    let mut hs = Handshake::new(client);
    let target = HostAddress::DomainName { host: "example.com".to_owned(), port: 443 };

    let server_task = tokio::spawn(async move {
        let mut buf = [0_u8; 1024];
        let n = server.read(&mut buf).await.expect("read request");
        let req = String::from_utf8(buf[..n].to_vec()).expect("utf8");
        server
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .expect("write response");
        req
    });

    hs.handshake_http_tunnel(&target, None, Some("user"), Some("password"))
        .await
        .expect("handshake should succeed");

    let req = server_task.await.expect("server task");
    assert!(req.contains("CONNECT example.com:443 HTTP/1.1\r\n"));
    assert!(req.contains("Host: example.com:443\r\n"));
    assert!(req.contains("Proxy-Authorization: Basic dXNlcjpwYXNzd29yZA==\r\n"));
}

#[tokio::test]
async fn http_tunnel_omits_proxy_authorization_when_credentials_missing() {
    let (mut server, client) = tokio::io::duplex(1024);
    let mut hs = Handshake::new(client);
    let target = HostAddress::DomainName { host: "example.com".to_owned(), port: 443 };

    let server_task = tokio::spawn(async move {
        let mut buf = [0_u8; 1024];
        let n = server.read(&mut buf).await.expect("read request");
        let req = String::from_utf8(buf[..n].to_vec()).expect("utf8");
        server
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .expect("write response");
        req
    });

    hs.handshake_http_tunnel(&target, Some("tunelo/0.2.0"), None, None)
        .await
        .expect("handshake should succeed");

    let req = server_task.await.expect("server task");
    assert!(req.contains("User-Agent: tunelo/0.2.0\r\n"));
    assert!(!req.contains("Proxy-Authorization:"));
}

#[tokio::test]
async fn http_tunnel_rejects_non_200_status() {
    let (mut server, client) = tokio::io::duplex(1024);
    let mut hs = Handshake::new(client);
    let target = HostAddress::DomainName { host: "example.com".to_owned(), port: 443 };

    let server_task = tokio::spawn(async move {
        let mut buf = [0_u8; 1024];
        let _n = server.read(&mut buf).await.expect("read request");
        server
            .write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
            .await
            .expect("write response");
    });

    let err = hs.handshake_http_tunnel(&target, None, None, None).await.expect_err("should fail");
    assert!(err.to_string().contains("407"));
    server_task.await.expect("server task");
}
