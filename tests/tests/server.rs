use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::{HostAddress, Route};
use tunelo_client::ProxyClient;
use tunelo_integration_tests::{
    net::{connect_with_retry, reserve_port},
    proxy::{
        RunningProxyServer, http_endpoint, http_listener, mixed_listener, socks5_endpoint,
        socks5_listener,
    },
    service::RunningTestService,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn serves_socks5_and_http_listeners() {
    let echo = RunningTestService::spawn_tcp_echo().await;

    let (server, (socks_port, http_port)) = RunningProxyServer::start_with_retry(|| {
        let socks_port = reserve_port();
        let http_port = reserve_port();
        let config = tunelo_server::config::ServerConfig {
            shutdown: tunelo_server::config::ShutdownConfig {
                drain_timeout: Duration::from_secs(2),
            },
            listeners: vec![socks5_listener("socks", socks_port), http_listener("http", http_port)],
            upstream: None,
            limits: tunelo_server::config::LimitsConfig::default(),
            timeouts: tunelo_server::config::TimeoutsConfig::default(),
            acl: tunelo_server::config::AclConfig::default(),
        };
        (config, (socks_port, http_port))
    });

    // SOCKS5 listener
    let socks_client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(socks5_endpoint(socks_port)));
    let mut s = connect_with_retry(&socks_client, &HostAddress::from(echo.addr)).await;
    s.write_all(b"via-socks").await.expect("write");
    let mut buf = [0_u8; 9];
    let _n = s.read_exact(&mut buf).await.expect("read");
    assert_eq!(&buf, b"via-socks");
    drop(s);

    // HTTP tunnel listener
    let http_client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(http_endpoint(http_port)));
    let mut s = connect_with_retry(&http_client, &HostAddress::from(echo.addr)).await;
    s.write_all(b"via-http").await.expect("write");
    let mut buf = [0_u8; 8];
    let _n = s.read_exact(&mut buf).await.expect("read");
    assert_eq!(&buf, b"via-http");
    drop(s);

    server.shutdown().await;
    echo.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mixed_listener_serves_socks5_and_http_on_same_port() {
    let echo = RunningTestService::spawn_tcp_echo().await;

    let (server, port) = RunningProxyServer::start_direct_with_retry("mixed", mixed_listener);

    // SOCKS5 over mixed port
    let socks_client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(socks5_endpoint(port)));
    let mut s = connect_with_retry(&socks_client, &HostAddress::from(echo.addr)).await;
    s.write_all(b"via-socks").await.expect("write");
    let mut buf = [0_u8; 9];
    let _n = s.read_exact(&mut buf).await.expect("read");
    assert_eq!(&buf, b"via-socks");
    drop(s);

    // HTTP tunnel over same mixed port
    let http_client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(http_endpoint(port)));
    let mut s = connect_with_retry(&http_client, &HostAddress::from(echo.addr)).await;
    s.write_all(b"via-http").await.expect("write");
    let mut buf = [0_u8; 8];
    let _n = s.read_exact(&mut buf).await.expect("read");
    assert_eq!(&buf, b"via-http");
    drop(s);

    server.shutdown().await;
    echo.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn multiple_mixed_listeners_on_different_ports() {
    let echo = RunningTestService::spawn_tcp_echo().await;

    let (server, ports) = RunningProxyServer::start_with_retry(|| {
        let port_a = reserve_port();
        let port_b = reserve_port();
        let config = tunelo_server::config::ServerConfig {
            shutdown: tunelo_server::config::ShutdownConfig {
                drain_timeout: Duration::from_secs(2),
            },
            listeners: vec![mixed_listener("mixed-a", port_a), mixed_listener("mixed-b", port_b)],
            upstream: None,
            limits: tunelo_server::config::LimitsConfig::default(),
            timeouts: tunelo_server::config::TimeoutsConfig::default(),
            acl: tunelo_server::config::AclConfig::default(),
        };
        (config, [port_a, port_b])
    });

    for port in ports {
        let socks_client = ProxyClient::builder()
            .connect_timeout(Duration::from_secs(5))
            .build(Route::single(socks5_endpoint(port)));
        let mut s = connect_with_retry(&socks_client, &HostAddress::from(echo.addr)).await;
        s.write_all(b"ping").await.expect("write");
        let mut buf = [0_u8; 4];
        let _n = s.read_exact(&mut buf).await.expect("read");
        assert_eq!(&buf, b"ping");
        drop(s);

        let http_client = ProxyClient::builder()
            .connect_timeout(Duration::from_secs(5))
            .build(Route::single(http_endpoint(port)));
        let mut s = connect_with_retry(&http_client, &HostAddress::from(echo.addr)).await;
        s.write_all(b"pong").await.expect("write");
        let mut buf = [0_u8; 4];
        let _n = s.read_exact(&mut buf).await.expect("read");
        assert_eq!(&buf, b"pong");
        drop(s);
    }

    server.shutdown().await;
    echo.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_tunnel_proxies_to_http_service() {
    let http = RunningTestService::spawn_http(None).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("http-proxy", http_listener);

    let client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(http_endpoint(proxy_port)));
    let mut stream = connect_with_retry(&client, &HostAddress::from(http.addr)).await;
    let resp = tunelo_integration_tests::net::http_get(
        &mut stream,
        &http.addr.to_string(),
        "/echo/hello-http",
    )
    .await;
    assert_eq!(resp.status_code, 200);
    assert_eq!(resp.body, b"hello-http");

    proxy.shutdown().await;
    http.shutdown().await;
}
