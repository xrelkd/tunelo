use tunelo_base::ProxyEndpoint;
use tunelo_checker::{CheckOptions, Checker, ProbeSpec};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let target: ProxyEndpoint = "socks5://127.0.0.1:1080".parse()?;
    let checker = Checker::new(CheckOptions::default(), vec![ProbeSpec::TcpConnect])?;
    let reports = checker.check_all(vec![target]).await?;
    for report in reports {
        println!("{} passed={}", report.target, report.passed);
        for probe in &report.probes {
            println!("  {} {}", probe.probe.name(), probe.status);
        }
    }
    Ok(())
}
