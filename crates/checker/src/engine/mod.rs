mod error;
mod event;
mod executor;

use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

use self::executor::Executor;
pub use self::{
    error::CheckerError,
    event::{CheckEvent, CheckSummary},
};
use crate::config::CheckTaskConfig;

/// Builder for checker runs.
#[derive(Clone, Debug)]
pub struct CheckerBuilder {
    task: CheckTaskConfig,
}

impl CheckerBuilder {
    #[must_use]
    pub const fn new(task: CheckTaskConfig) -> Self { Self { task } }

    /// Starts the checker run on the current Tokio runtime.
    ///
    /// # Errors
    ///
    /// Returns an error if the task is invalid.
    pub fn start(self) -> Result<RunningChecker, CheckerError> {
        // Basic validation early.
        if self.task.targets.is_empty() {
            return Err(CheckerError::NoTargets);
        }
        if self.task.probes.is_empty() {
            return Err(CheckerError::NoProbes);
        }

        let cancel = CancellationToken::new();
        let (event_sender, event_receiver) = mpsc::unbounded_channel();
        let (completion_sender, completion_receiver) = oneshot::channel();
        let executor = Executor::new(self.task, cancel.clone(), event_sender, completion_sender);
        drop(tokio::spawn(async move {
            executor.run().await;
        }));

        Ok(RunningChecker {
            handle: CheckerHandle { cancel },
            events: CheckerEvents { receiver: event_receiver },
            completion_receiver,
        })
    }
}

/// A started checker run.
#[derive(Debug)]
pub struct RunningChecker {
    handle: CheckerHandle,
    events: CheckerEvents,
    completion_receiver: oneshot::Receiver<Result<CheckSummary, CheckerError>>,
}

impl RunningChecker {
    #[must_use]
    pub const fn handle(&self) -> &CheckerHandle { &self.handle }

    #[must_use]
    pub const fn events(&mut self) -> &mut CheckerEvents { &mut self.events }

    /// Waits for completion and returns the summary.
    ///
    /// # Errors
    ///
    /// Returns an error if the checker fails.
    pub async fn wait(self) -> Result<CheckSummary, CheckerError> {
        self.completion_receiver.await.unwrap_or(Err(CheckerError::Stopped))
    }
}

/// Control handle for a running checker.
#[derive(Clone, Debug)]
pub struct CheckerHandle {
    cancel: CancellationToken,
}

impl CheckerHandle {
    /// Requests cancellation.
    #[tracing::instrument(name = "CheckerHandle::cancel", skip_all)]
    pub fn cancel(&self) { self.cancel.cancel(); }
}

/// Event receiver wrapper (hides Tokio receiver type).
#[derive(Debug)]
pub struct CheckerEvents {
    receiver: mpsc::UnboundedReceiver<CheckEvent>,
}

impl CheckerEvents {
    /// Receives the next event.
    pub async fn recv(&mut self) -> Option<CheckEvent> { self.receiver.recv().await }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CheckTaskConfig, ExecutionConfig, OutputConfig, ProbeConfig};

    #[tokio::test]
    async fn start_rejects_empty_targets() {
        let task = CheckTaskConfig {
            targets: vec![],
            probes: vec![ProbeConfig::Liveness],
            execution: ExecutionConfig::default(),
            output: OutputConfig::default(),
        };
        let err = CheckerBuilder::new(task).start().unwrap_err();
        assert!(matches!(err, CheckerError::NoTargets));
    }

    #[tokio::test]
    async fn start_rejects_empty_probes() {
        let task = CheckTaskConfig {
            targets: vec![crate::config::TargetConfig::Uri(
                "socks5://127.0.0.1:1".parse().unwrap(),
            )],
            probes: vec![],
            execution: ExecutionConfig::default(),
            output: OutputConfig::default(),
        };
        let err = CheckerBuilder::new(task).start().unwrap_err();
        assert!(matches!(err, CheckerError::NoProbes));
    }
}
