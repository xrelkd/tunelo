use std::time::Duration;

use tunelo_base::ProxyEndpoint;

use crate::report::probe::ProbeReport;

#[derive(Debug)]
pub struct TargetReport {
    pub target: ProxyEndpoint,
    pub passed: bool,
    pub duration: Duration,
    pub probes: Vec<ProbeReport>,
}

impl TargetReport {
    #[must_use]
    pub const fn is_passed(&self) -> bool { self.passed }

    pub fn failed_probes(&self) -> impl Iterator<Item = &ProbeReport> {
        self.probes.iter().filter(|p| !p.passed())
    }
}
