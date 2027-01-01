use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use tunelo_base::ProxyEndpoint;

use crate::{
    error::CheckError,
    execution::{
        events::{CheckControl, CheckEvent, CheckEvents, CheckRun},
        options::CheckOptions,
        worker::run_targets,
    },
    probe::ProbeSpec,
    report::TargetReport,
};

#[derive(Clone, Debug)]
pub struct Checker {
    options: CheckOptions,
    probes: Vec<ProbeSpec>,
}

impl Checker {
    /// Creates a new checker.
    ///
    /// # Errors
    ///
    /// Returns [`CheckError::NoProbes`] when no probes are configured.
    pub fn new(options: CheckOptions, probes: Vec<ProbeSpec>) -> Result<Self, CheckError> {
        if probes.is_empty() {
            return Err(CheckError::NoProbes);
        }
        Ok(Self { options, probes })
    }

    /// Starts checking `targets` and returns a streaming run handle.
    ///
    /// # Errors
    ///
    /// Returns [`CheckError::NoTargets`] when no targets are provided.
    pub fn start(&self, targets: Vec<ProxyEndpoint>) -> Result<CheckRun, CheckError> {
        if targets.is_empty() {
            return Err(CheckError::NoTargets);
        }

        let cancel = CancellationToken::new();
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        let (done_tx, done_rx) = oneshot::channel();
        let options = self.options.clone();
        let probes = self.probes.clone();

        drop(tokio::spawn({
            let cancel = cancel.clone();
            async move {
                let result = run_targets(targets, options, probes, cancel, event_tx).await;
                drop(done_tx.send(result));
            }
        }));

        Ok(CheckRun {
            control: CheckControl::new(cancel),
            events: CheckEvents { receiver: event_rx },
            completion: done_rx,
        })
    }

    /// Checks all targets and collects their reports.
    ///
    /// # Errors
    ///
    /// Returns an error when validation fails or the run stops unexpectedly.
    pub async fn check_all(
        &self,
        targets: Vec<ProxyEndpoint>,
    ) -> Result<Vec<TargetReport>, CheckError> {
        let mut run = self.start(targets)?;
        let mut reports = Vec::new();
        while let Some(event) = run.events_mut().recv().await {
            if let CheckEvent::TargetCompleted { report, .. } = event {
                reports.push(report);
            }
        }
        let _summary = run.wait().await?;
        Ok(reports)
    }
}
