use std::sync::Arc;

use futures::stream::{FuturesUnordered, StreamExt};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use tunelo_base::ProxyEndpoint;

use crate::{
    config::{CheckTaskConfig, HttpMethodConfig, ProbeConfig, TargetConfig},
    engine::{
        error::CheckerError,
        event::{CheckEvent, CheckSummary},
    },
    prober::{BasicProber, HttpProber, LivenessProber, Prober},
    report::TaskReport,
    simple::SimpleProxyChecker,
};

pub struct Executor {
    task: CheckTaskConfig,
    cancel: CancellationToken,
    event_sender: mpsc::UnboundedSender<CheckEvent>,
    completion_sender: Option<oneshot::Sender<Result<CheckSummary, CheckerError>>>,
}

impl Executor {
    pub const fn new(
        task: CheckTaskConfig,
        cancel: CancellationToken,
        event_sender: mpsc::UnboundedSender<CheckEvent>,
        completion_sender: oneshot::Sender<Result<CheckSummary, CheckerError>>,
    ) -> Self {
        Self { task, cancel, event_sender, completion_sender: Some(completion_sender) }
    }

    #[tracing::instrument(name = "CheckerExecutor::run", skip_all)]
    pub async fn run(mut self) {
        let result = self.run_inner().await;
        if let Some(tx) = self.completion_sender.take() {
            drop(tx.send(result));
        }
    }

    async fn run_inner(&self) -> Result<CheckSummary, CheckerError> {
        let targets = load_targets(&self.task.targets)?;
        if targets.is_empty() {
            return Err(CheckerError::NoTargets);
        }
        let probers = build_probers(&self.task.probes)?;
        if probers.is_empty() {
            return Err(CheckerError::NoProbes);
        }

        drop(self.event_sender.send(CheckEvent::Started { total_targets: targets.len() }));

        let max = self.task.execution.max_concurrency.max(1);
        let sem = Arc::new(Semaphore::new(max));
        let mut futs = FuturesUnordered::new();

        for (index, target) in targets.into_iter().enumerate() {
            if self.cancel.is_cancelled() {
                break;
            }
            let permit = tokio::select! {
                () = self.cancel.cancelled() => break,
                p = sem.clone().acquire_owned() => p.expect("semaphore closed"),
            };
            let probers = probers.clone();
            let timeout = Some(self.task.execution.per_probe_timeout);
            let cancel = self.cancel.clone();
            let event_sender = self.event_sender.clone();
            futs.push(tokio::spawn(async move {
                let _permit = permit;
                if cancel.is_cancelled() {
                    return None;
                }
                let checker = SimpleProxyChecker::with_probers(target, &probers);
                let report = checker.run_parallel(timeout).await;
                drop(
                    event_sender
                        .send(CheckEvent::TargetCompleted { index, report: report.clone() }),
                );
                Some(report)
            }));
        }

        let mut reports: Vec<TaskReport> = Vec::new();
        while let Some(res) = futs.next().await {
            match res {
                Ok(Some(report)) => reports.push(report),
                Ok(None) => {}
                Err(err) => tracing::warn!("checker task join error: {err}"),
            }
        }

        let summary = CheckSummary::from_reports(&reports);
        drop(self.event_sender.send(CheckEvent::Finished { summary: summary.clone() }));
        Ok(summary)
    }
}

fn load_targets(configs: &[TargetConfig]) -> Result<Vec<ProxyEndpoint>, CheckerError> {
    let mut out = Vec::new();
    for c in configs {
        match c {
            TargetConfig::Uri(host) => out.push(host.clone()),
            TargetConfig::File(file) => {
                let content = std::fs::read_to_string(file).map_err(|source| {
                    CheckerError::ReadTargetsFile { path: file.clone(), source }
                })?;
                for line in content.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    let host: ProxyEndpoint = line.parse().map_err(|source| {
                        CheckerError::ParseTargetLine { line: line.to_owned(), source }
                    })?;
                    out.push(host);
                }
            }
        }
    }
    Ok(out)
}

fn build_probers(configs: &[ProbeConfig]) -> Result<Vec<Prober>, CheckerError> {
    let mut out = Vec::new();
    for c in configs {
        let p = match c {
            ProbeConfig::Liveness => LivenessProber.into(),
            ProbeConfig::Basic { target } => BasicProber::new(target.clone()).into(),
            ProbeConfig::Http { method, url, expect_status } => {
                let parsed = url::Url::parse(url)
                    .map_err(|source| CheckerError::InvalidProbeUrl { url: url.clone(), source })?;
                let p = match method {
                    HttpMethodConfig::Get => HttpProber::get(parsed, *expect_status),
                    HttpMethodConfig::Head => HttpProber::head(parsed, *expect_status),
                    HttpMethodConfig::Delete => HttpProber::delete(parsed, *expect_status),
                };
                p.into()
            }
        };
        out.push(p);
    }
    Ok(out)
}
