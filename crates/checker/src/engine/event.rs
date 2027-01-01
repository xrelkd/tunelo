use crate::report::TaskReport;

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum CheckEvent {
    Started { total_targets: usize },
    TargetCompleted { index: usize, report: TaskReport },
    Finished { summary: CheckSummary },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CheckSummary {
    pub total: usize,
    pub alive: usize,
    pub dead: usize,
}

impl CheckSummary {
    #[must_use]
    pub fn from_reports(reports: &[TaskReport]) -> Self {
        let total = reports.len();
        let alive = reports.iter().filter(|r| r.is_proxy_server_alive()).count();
        Self { total, alive, dead: total.saturating_sub(alive) }
    }
}
