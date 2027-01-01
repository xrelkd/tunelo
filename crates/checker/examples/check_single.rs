use std::time::Duration;

use tunelo_base::{HostAddress, ProxyEndpoint};
use tunelo_checker::{BasicProber, HttpProber, SimpleProxyChecker};
use url::Url;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proxy: ProxyEndpoint = "socks5://127.0.0.1:1080".parse()?;
    let checker = SimpleProxyChecker::with_probers(
        proxy,
        &[
            BasicProber::new(HostAddress::new("example.com", 80)).into(),
            HttpProber::get(Url::parse("https://httpbin.org/ip")?, 200).into(),
        ],
    );

    let report = checker.run_parallel(Some(Duration::from_secs(5))).await;
    println!("alive={}", report.is_proxy_server_alive());
    println!("proxy={}", report.proxy_server);
    Ok(())
}
