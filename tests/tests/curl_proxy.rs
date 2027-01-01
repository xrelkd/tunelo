use tunelo_integration_tests::{
    net::pseudo_random_bytes,
    proxy::{RunningProxyServer, http_listener, socks5_listener},
    service::RunningTestService,
    tools::{curl_available, curl_stdout, curl_stdout_bytes, http_proxy_url, socks5_proxy_url},
};

fn skip_if_no_curl() -> bool {
    if curl_available() {
        return false;
    }
    eprintln!("skipping curl integration test: curl not found in PATH");
    true
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn curl_uses_http_proxy_for_get_requests() {
    if skip_if_no_curl() {
        return;
    }

    let http = RunningTestService::spawn_http(None).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("curl-http-proxy", http_listener);

    let proxy_url = http_proxy_url(std::net::SocketAddr::from(([127, 0, 0, 1], proxy_port)));
    let target = format!("http://{}/ping", http.addr);
    let body = curl_stdout(&["--silent", "--show-error", "--proxy", &proxy_url, &target]);
    assert_eq!(body, "pong");

    let target = format!("http://{}/echo/hello-from-curl", http.addr);
    let body = curl_stdout(&["--silent", "--show-error", "--proxy", &proxy_url, &target]);
    assert_eq!(body, "hello-from-curl");

    proxy.shutdown().await;
    http.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn curl_uses_socks5_proxy_for_get_requests() {
    if skip_if_no_curl() {
        return;
    }

    let http = RunningTestService::spawn_http(None).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("curl-socks5-proxy", socks5_listener);

    let proxy_url = socks5_proxy_url(std::net::SocketAddr::from(([127, 0, 0, 1], proxy_port)));
    let target = format!("http://{}/ping", http.addr);
    let body = curl_stdout(&["--silent", "--show-error", "--proxy", &proxy_url, &target]);
    assert_eq!(body, "pong");

    let target = format!("http://{}/health", http.addr);
    let body = curl_stdout(&["--silent", "--show-error", "--proxy", &proxy_url, &target]);
    assert_eq!(body, "ok");

    proxy.shutdown().await;
    http.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn curl_downloads_binary_payload_through_http_and_socks5_proxies() {
    if skip_if_no_curl() {
        return;
    }

    let temp = std::env::temp_dir().join(format!(
        "tunelo-curl-payload-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir_all(&temp).expect("create temp dir");
    let payload = pseudo_random_bytes(128 * 1024, 0xCAFE_BABE);
    let file_path = temp.join("payload.bin");
    std::fs::write(&file_path, &payload).expect("write payload");

    let http = RunningTestService::spawn_http(Some(temp.clone())).await;

    // HTTP proxy
    let (http_proxy_server, http_proxy_port) =
        RunningProxyServer::start_direct_with_retry("curl-http", http_listener);
    let http_proxy = http_proxy_url(std::net::SocketAddr::from(([127, 0, 0, 1], http_proxy_port)));
    let target = format!("http://{}/payload.bin", http.addr);
    let got = curl_stdout_bytes(&["--silent", "--show-error", "--proxy", &http_proxy, &target]);
    assert_eq!(got, payload);
    http_proxy_server.shutdown().await;

    // SOCKS5 proxy
    let (socks_proxy_server, socks_proxy_port) =
        RunningProxyServer::start_direct_with_retry("curl-socks5", socks5_listener);
    let socks_proxy =
        socks5_proxy_url(std::net::SocketAddr::from(([127, 0, 0, 1], socks_proxy_port)));
    let got = curl_stdout_bytes(&["--silent", "--show-error", "--proxy", &socks_proxy, &target]);
    assert_eq!(got, payload);
    socks_proxy_server.shutdown().await;

    http.shutdown().await;
    drop(std::fs::remove_dir_all(temp));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn curl_fetches_response_headers_through_http_proxy() {
    if skip_if_no_curl() {
        return;
    }

    let http = RunningTestService::spawn_http(None).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("curl-head", http_listener);
    let proxy_url = http_proxy_url(std::net::SocketAddr::from(([127, 0, 0, 1], proxy_port)));
    let target = format!("http://{}/health", http.addr);

    // -I (HEAD) through HTTP proxy verifies header path/status handling.
    let headers = curl_stdout(&["--silent", "--show-error", "--proxy", &proxy_url, "-I", &target]);
    assert!(headers.starts_with("HTTP/1.1 200") || headers.starts_with("HTTP/1.0 200"));
    assert!(headers.to_lowercase().contains("content-length:"));

    proxy.shutdown().await;
    http.shutdown().await;
}
