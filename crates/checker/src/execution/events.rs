use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

use crate::{
    error::CheckError,
    report::{CheckSummary, TargetReport},
};

#[derive(Debug)]
pub struct CheckRun {
    pub(super) control: CheckControl,
    pub(super) events: CheckEvents,
    pub(super) completion: oneshot::Receiver<Result<CheckSummary, CheckError>>,
}

impl CheckRun {
    #[must_use]
    pub const fn control(&self) -> &CheckControl { &self.control }

    #[must_use]
    pub const fn events_mut(&mut self) -> &mut CheckEvents { &mut self.events }

    /// Waits for the run to complete.
    ///
    /// # Errors
    ///
    /// Returns [`CheckError::Stopped`] if the run was aborted unexpectedly.
    pub async fn wait(self) -> Result<CheckSummary, CheckError> {
        self.completion.await.unwrap_or(Err(CheckError::Stopped))
    }
}

#[derive(Clone, Debug)]
pub struct CheckControl {
    cancel: CancellationToken,
}

impl CheckControl {
    pub(super) const fn new(cancel: CancellationToken) -> Self { Self { cancel } }

    pub fn cancel(&self) { self.cancel.cancel(); }
}

#[derive(Debug)]
pub struct CheckEvents {
    pub(super) receiver: mpsc::UnboundedReceiver<CheckEvent>,
}

impl CheckEvents {
    pub async fn recv(&mut self) -> Option<CheckEvent> { self.receiver.recv().await }
}

#[derive(Debug)]
pub enum CheckEvent {
    Started { total: usize },
    TargetCompleted { index: usize, report: TargetReport },
    Finished { summary: CheckSummary },
}
