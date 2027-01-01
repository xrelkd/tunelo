use tunelo_base::ProxyEndpoint;
use tunelo_checker::{CheckEvent, CheckOptions, Checker, ProbeSpec};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let targets: Vec<ProxyEndpoint> =
        vec!["socks5://127.0.0.1:1080".parse()?, "http://127.0.0.1:8080".parse()?];

    let checker = Checker::new(CheckOptions::default(), vec![ProbeSpec::TcpConnect])?;
    let mut run = checker.start(targets)?;

    while let Some(event) = run.events_mut().recv().await {
        match event {
            CheckEvent::Started { total } => println!("started: total={total}"),
            CheckEvent::TargetCompleted { index, report } => {
                println!("#{index} {} passed={}", report.target, report.passed);
            }
            CheckEvent::Finished { summary } => {
                println!(
                    "finished: total={} passed={} failed={}",
                    summary.total, summary.passed, summary.failed
                );
            }
        }
    }

    let _summary = run.wait().await?;
    Ok(())
}
