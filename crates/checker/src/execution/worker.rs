use std::{sync::Arc, time::Instant};

use futures::stream::{FuturesUnordered, StreamExt};
use tokio::sync::{Semaphore, mpsc};
use tokio_util::sync::CancellationToken;
use tunelo_base::ProxyEndpoint;

use crate::{
    error::CheckError,
    execution::{events::CheckEvent, options::CheckOptions},
    probe::ProbeSpec,
    report::{CheckSummary, TargetReport},
};

pub(super) async fn run_targets(
    targets: Vec<ProxyEndpoint>,
    options: CheckOptions,
    probes: Vec<ProbeSpec>,
    cancel: CancellationToken,
    events: mpsc::UnboundedSender<CheckEvent>,
) -> Result<CheckSummary, CheckError> {
    drop(events.send(CheckEvent::Started { total: targets.len() }));

    let concurrency = options.concurrency.max(1);
    let semaphore = Arc::new(Semaphore::new(concurrency));
    let mut tasks = FuturesUnordered::new();

    for (index, target) in targets.into_iter().enumerate() {
        if cancel.is_cancelled() {
            break;
        }
        let permit = tokio::select! {
            () = cancel.cancelled() => break,
            permit = semaphore.clone().acquire_owned() => permit.expect("semaphore closed"),
        };
        let probes = probes.clone();
        let options = options.clone();
        let cancel = cancel.clone();
        let events = events.clone();
        tasks.push(tokio::spawn(async move {
            let _permit = permit;
            if cancel.is_cancelled() {
                return None;
            }
            let report = check_target(target, &probes, &options).await;
            let passed = report.is_passed();
            drop(events.send(CheckEvent::TargetCompleted { index, report }));
            Some(passed)
        }));
    }

    let mut total = 0usize;
    let mut passed_count = 0usize;
    while let Some(result) = tasks.next().await {
        match result {
            Ok(Some(passed)) => {
                total += 1;
                if passed {
                    passed_count += 1;
                }
            }
            Ok(None) => {}
            Err(err) => tracing::warn!("checker task join error: {err}"),
        }
    }

    let summary =
        CheckSummary { total, passed: passed_count, failed: total.saturating_sub(passed_count) };
    drop(events.send(CheckEvent::Finished { summary: summary.clone() }));
    Ok(summary)
}

async fn check_target(
    target: ProxyEndpoint,
    probes: &[ProbeSpec],
    options: &CheckOptions,
) -> TargetReport {
    let started = Instant::now();
    let mut reports = Vec::with_capacity(probes.len());
    let mut passed = true;

    for probe in probes {
        let report = run_probe_with_retry(&target, probe, options).await;
        if !report.passed() {
            passed = false;
        }
        reports.push(report);
    }

    TargetReport { target, passed, duration: started.elapsed(), probes: reports }
}

async fn run_probe_with_retry(
    target: &ProxyEndpoint,
    probe: &ProbeSpec,
    options: &CheckOptions,
) -> crate::report::ProbeReport {
    let attempts = options.retries.saturating_add(1);
    let mut last = None;
    for attempt in 0..attempts {
        let report = probe.run(target, options.per_probe_timeout).await;
        let passed = report.passed();
        last = Some(report);
        if passed || attempt + 1 == attempts {
            break;
        }
        if !options.backoff.is_zero() {
            tokio::time::sleep(options.backoff).await;
        }
    }
    last.expect("at least one attempt")
}
