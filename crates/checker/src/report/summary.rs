use crate::report::target::TargetReport;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
}

impl CheckSummary {
    #[must_use]
    pub fn from_reports(reports: &[TargetReport]) -> Self {
        let total = reports.len();
        let passed = reports.iter().filter(|r| r.is_passed()).count();
        Self { total, passed, failed: total.saturating_sub(passed) }
    }
}
