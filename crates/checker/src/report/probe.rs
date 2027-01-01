use std::{fmt, time::Duration};

use tunelo_base::HostAddress;
use url::Url;

use crate::{
    error::ProbeError,
    probe::{HttpMethod, ProbeSpec},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProbeStatus {
    Passed,
    Failed,
    TimedOut,
    Skipped,
}

impl ProbeStatus {
    #[must_use]
    pub const fn is_passed(self) -> bool { matches!(self, Self::Passed) }
}

impl fmt::Display for ProbeStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::Skipped => "skipped",
        };
        f.write_str(s)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProbeDetail {
    TcpThroughProxy { destination: HostAddress },
    Http { method: HttpMethod, url: Url, status_code: u16 },
}

#[derive(Debug)]
pub struct ProbeReport {
    pub probe: ProbeSpec,
    pub status: ProbeStatus,
    pub latency: Duration,
    pub detail: Option<ProbeDetail>,
    pub error: Option<ProbeError>,
}

impl ProbeReport {
    #[must_use]
    pub const fn passed(&self) -> bool { self.status.is_passed() }
}
