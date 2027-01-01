use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tunelo_base::{HostAddress, Route};
use tunelo_client::ProxyClient;
use tunelo_integration_tests::{
    net::{connect_with_retry, pseudo_random_bytes},
    proxy::{RunningProxyServer, http_endpoint, http_listener, socks5_endpoint, socks5_listener},
    service::RunningTestService,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connects_through_socks5_proxy_to_tcp_echo_service() {
    let echo = RunningTestService::spawn_tcp_echo().await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("socks5", socks5_listener);

    let client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(socks5_endpoint(proxy_port)));

    let mut stream = connect_with_retry(&client, &HostAddress::from(echo.addr)).await;

    stream.write_all(b"hello-tunelo").await.expect("write hello");
    let mut buf = [0_u8; 12];
    let _n = stream.read_exact(&mut buf).await.expect("read hello");
    assert_eq!(&buf, b"hello-tunelo");

    stream.write_all(b"ping\n").await.expect("write ping");
    let mut pong = [0_u8; 5];
    let _n = stream.read_exact(&mut pong).await.expect("read pong");
    assert_eq!(&pong, b"pong\n");

    drop(stream);
    proxy.shutdown().await;
    echo.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connects_through_http_tunnel_proxy_to_http_service() {
    let http = RunningTestService::spawn_http(None).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("http-proxy", http_listener);

    let client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(http_endpoint(proxy_port)));

    let mut stream = connect_with_retry(&client, &HostAddress::from(http.addr)).await;
    let resp =
        tunelo_integration_tests::net::http_get(&mut stream, &http.addr.to_string(), "/ping").await;
    assert_eq!(resp.status_code, 200);
    assert_eq!(resp.body, b"pong");

    proxy.shutdown().await;
    http.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn routes_through_two_proxy_hops_and_transfers_random_payload() {
    let echo = RunningTestService::spawn_tcp_echo().await;

    let (hop1, hop1_port) = RunningProxyServer::start_direct_with_retry("hop1", socks5_listener);
    let (hop2, hop2_port) = RunningProxyServer::start_direct_with_retry("hop2", http_listener);

    let route = Route::try_new(vec![socks5_endpoint(hop1_port), http_endpoint(hop2_port)])
        .expect("valid route");
    assert_eq!(route.len(), 2);

    let client = ProxyClient::builder().connect_timeout(Duration::from_secs(8)).build(route);
    let mut stream = connect_with_retry(&client, &HostAddress::from(echo.addr)).await;

    stream.write_all(b"hello-via-chain").await.expect("write hello");
    let mut hello = [0_u8; 15];
    let _n = stream.read_exact(&mut hello).await.expect("read hello");
    assert_eq!(&hello, b"hello-via-chain");

    stream.write_all(b"ping\n").await.expect("write ping");
    let mut pong = [0_u8; 5];
    let _n = stream.read_exact(&mut pong).await.expect("read pong");
    assert_eq!(&pong, b"pong\n");

    let payload = pseudo_random_bytes(256 * 1024, 0x00C0_FFEE);
    let mut sent = 0;
    while sent < payload.len() {
        let end = (sent + 4096).min(payload.len());
        stream.write_all(&payload[sent..end]).await.expect("write random chunk");
        sent = end;
    }
    let mut received = vec![0_u8; payload.len()];
    let _n = stream.read_exact(&mut received).await.expect("read random echo");
    assert_eq!(received, payload);

    stream.write_all(b"ping\n").await.expect("write ping after transfer");
    let mut pong2 = [0_u8; 5];
    let _n = stream.read_exact(&mut pong2).await.expect("read pong after transfer");
    assert_eq!(&pong2, b"pong\n");

    drop(stream);
    hop1.shutdown().await;
    hop2.shutdown().await;
    echo.shutdown().await;
}
