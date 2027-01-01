use std::time::Duration;

use tunelo_checker::{
    CheckEvent, CheckerBuilder,
    config::{
        CheckTaskConfig, ExecutionConfig, OutputConfig, OutputFormat, ProbeConfig, TargetConfig,
    },
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let task = CheckTaskConfig {
        targets: vec![TargetConfig::Uri("socks5://127.0.0.1:1080".parse()?)],
        probes: vec![ProbeConfig::Liveness],
        execution: ExecutionConfig {
            max_concurrency: 16,
            per_probe_timeout: Duration::from_secs(3),
            per_target_timeout: Some(Duration::from_secs(10)),
            retries: 0,
            backoff: Duration::from_millis(200),
        },
        output: OutputConfig { format: OutputFormat::Table, path: None, include_failures: true },
    };

    let mut running = CheckerBuilder::new(task).start()?;
    while let Some(event) = running.events().recv().await {
        match event {
            CheckEvent::Started { total_targets } => {
                println!("started: {total_targets}");
            }
            CheckEvent::TargetCompleted { index, report } => {
                println!(
                    "#{index} {} alive={}",
                    report.proxy_server,
                    report.is_proxy_server_alive()
                );
            }
            CheckEvent::Finished { summary } => {
                println!(
                    "summary: total={} alive={} dead={}",
                    summary.total, summary.alive, summary.dead
                );
            }
            _ => {}
        }
    }

    let _summary = running.wait().await?;
    Ok(())
}
