use std::time::Duration;

use tunelo_base::HostAddress;
use tunelo_checker::{CheckOptions, Checker, HttpMethod, ProbeSpec};
use tunelo_integration_tests::{
    proxy::{RunningProxyServer, http_endpoint, http_listener, socks5_endpoint, socks5_listener},
    service::RunningTestService,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checks_proxy_liveness_and_tcp_through_proxy() {
    let echo = RunningTestService::spawn_tcp_echo().await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("checker-socks5", socks5_listener);

    let target = socks5_endpoint(proxy_port);
    let checker = Checker::new(
        CheckOptions {
            concurrency: 2,
            per_probe_timeout: Some(Duration::from_secs(5)),
            retries: 0,
            backoff: Duration::from_millis(50),
        },
        vec![
            ProbeSpec::TcpConnect,
            ProbeSpec::TcpThroughProxy { destination: HostAddress::from(echo.addr) },
        ],
    )
    .expect("checker");

    let reports = checker.check_all(vec![target.clone()]).await.expect("check_all");
    assert_eq!(reports.len(), 1);
    let report = &reports[0];
    assert!(report.is_passed(), "report should pass: {report:?}");
    assert_eq!(report.target, target);
    assert_eq!(report.probes.len(), 2);
    assert!(report.probes.iter().all(tunelo_checker::ProbeReport::passed));

    proxy.shutdown().await;
    echo.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checks_multiple_proxy_targets() {
    let (hop1, hop1_port) = RunningProxyServer::start_direct_with_retry("hop1", socks5_listener);
    let (hop2, hop2_port) = RunningProxyServer::start_direct_with_retry("hop2", http_listener);

    let checker =
        Checker::new(CheckOptions::default(), vec![ProbeSpec::TcpConnect]).expect("checker");
    let reports = checker
        .check_all(vec![socks5_endpoint(hop1_port), http_endpoint(hop2_port)])
        .await
        .expect("reports");
    assert_eq!(reports.len(), 2);
    assert!(reports.iter().all(tunelo_checker::TargetReport::is_passed));

    hop1.shutdown().await;
    hop2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checks_http_through_proxy_to_local_http_service() {
    let http = RunningTestService::spawn_http(None).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("checker-http", socks5_listener);

    let url = url::Url::parse(&format!("http://{}/ping", http.addr)).expect("url");
    let checker = Checker::new(
        CheckOptions {
            concurrency: 1,
            per_probe_timeout: Some(Duration::from_secs(5)),
            retries: 0,
            backoff: Duration::from_millis(50),
        },
        vec![ProbeSpec::HttpThroughProxy { method: HttpMethod::Get, url, expected_status: 200 }],
    )
    .expect("checker");

    let reports = checker.check_all(vec![socks5_endpoint(proxy_port)]).await.expect("reports");
    assert_eq!(reports.len(), 1);
    assert!(reports[0].is_passed(), "http probe should pass: {:?}", reports[0]);

    proxy.shutdown().await;
    http.shutdown().await;
}
