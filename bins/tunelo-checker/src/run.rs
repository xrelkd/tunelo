use std::time::Duration;

use tunelo_base::{HostAddress, ProxyEndpoint};
use tunelo_checker::{CheckEvent, CheckOptions, Checker, HttpMethod, ProbeSpec};

use crate::{
    cli::{Cli, OutputFormatArg},
    error::Error,
    job::{self, JobFile, OutputConfig, OutputFormat},
    output::OutputSink,
};

pub fn execute(cli: &Cli) -> Result<i32, Error> {
    let job = match &cli.job {
        Some(path) => Some(job::load_job_file(path)?),
        None => None,
    };

    let targets = collect_targets(cli, job.as_ref())?;
    let probes = collect_probes(cli, job.as_ref())?;
    let options = collect_options(cli, job.as_ref());
    let output = collect_output(cli, job.as_ref());

    let rt = tokio::runtime::Builder::new_multi_thread()
        .thread_name("tunelo-checker")
        .enable_all()
        .build()
        .map_err(|source| Error::Runtime { source })?;

    let summary = rt.block_on(run_check(targets, probes, options, &output))?;

    if cli.fail_on_error && summary.failed > 0 { Ok(1) } else { Ok(0) }
}

async fn run_check(
    targets: Vec<ProxyEndpoint>,
    probes: Vec<ProbeSpec>,
    options: CheckOptions,
    output: &OutputConfig,
) -> Result<tunelo_checker::CheckSummary, Error> {
    let checker = Checker::new(options, probes).map_err(|source| Error::Checker { source })?;
    let mut run = checker.start(targets).map_err(|source| Error::Checker { source })?;
    let mut sink = OutputSink::new(output)?;

    while let Some(event) = run.events_mut().recv().await {
        if let CheckEvent::TargetCompleted { report, .. } = event {
            sink.emit_target(report)?;
        }
    }

    let summary = run.wait().await.map_err(|source| Error::Checker { source })?;
    sink.finish(&summary)?;
    Ok(summary)
}

fn collect_targets(cli: &Cli, job: Option<&JobFile>) -> Result<Vec<ProxyEndpoint>, Error> {
    let mut targets = Vec::new();
    for value in &cli.targets {
        targets.push(parse_target(value)?);
    }
    for path in &cli.targets_files {
        targets.extend(job::load_targets_file(path)?);
    }
    if let Some(job) = job {
        targets.extend(job.load_targets()?);
    }
    if targets.is_empty() {
        return Err(Error::NoTargets);
    }
    Ok(targets)
}

fn collect_probes(cli: &Cli, job: Option<&JobFile>) -> Result<Vec<ProbeSpec>, Error> {
    let mut probes = Vec::new();
    if cli.tcp_connect {
        probes.push(ProbeSpec::TcpConnect);
    }
    for dest in &cli.tcp_dests {
        let destination = dest
            .parse::<HostAddress>()
            .map_err(|source| Error::InvalidDestination { value: dest.clone(), source })?;
        probes.push(ProbeSpec::TcpThroughProxy { destination });
    }
    if !cli.http_urls.is_empty() {
        let method = parse_http_method(&cli.http_method)?;
        for url in &cli.http_urls {
            let url =
                url.parse().map_err(|source| Error::InvalidUrl { value: url.clone(), source })?;
            probes.push(ProbeSpec::HttpThroughProxy {
                method,
                url,
                expected_status: cli.expect_status,
            });
        }
    }
    if probes.is_empty()
        && let Some(job) = job
    {
        probes.extend(job.load_probes()?);
    }
    if probes.is_empty() {
        probes.push(ProbeSpec::TcpConnect);
    }
    Ok(probes)
}

fn collect_options(cli: &Cli, job: Option<&JobFile>) -> CheckOptions {
    let mut options = job.map_or_else(CheckOptions::default, |j| j.options.clone().into());
    if let Some(concurrency) = cli.concurrency {
        options.concurrency = concurrency;
    }
    if let Some(timeout_ms) = cli.timeout_ms {
        options.per_probe_timeout = Some(Duration::from_millis(timeout_ms));
    }
    if let Some(retries) = cli.retries {
        options.retries = retries;
    }
    if let Some(backoff_ms) = cli.backoff_ms {
        options.backoff = Duration::from_millis(backoff_ms);
    }
    options
}

fn collect_output(cli: &Cli, job: Option<&JobFile>) -> OutputConfig {
    let mut output = job.map_or_else(OutputConfig::default, |j| j.output.clone());
    if let Some(format) = cli.format {
        output.format = match format {
            OutputFormatArg::Table => OutputFormat::Table,
            OutputFormatArg::Json => OutputFormat::Json,
            OutputFormatArg::Jsonl => OutputFormat::Jsonl,
        };
    }
    if let Some(path) = cli.output.clone() {
        output.path = Some(path);
    }
    output
}

fn parse_target(value: &str) -> Result<ProxyEndpoint, Error> {
    value.parse().map_err(|source| Error::InvalidTarget { value: value.to_owned(), source })
}

fn parse_http_method(value: &str) -> Result<HttpMethod, Error> {
    match value.to_ascii_uppercase().as_str() {
        "GET" => Ok(HttpMethod::Get),
        "HEAD" => Ok(HttpMethod::Head),
        "DELETE" => Ok(HttpMethod::Delete),
        _ => Err(Error::InvalidHttpMethod { value: value.to_owned() }),
    }
}
