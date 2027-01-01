use tunelo_base::ProxyEndpoint;
use tunelo_client::{ProxyClient, Route};

use crate::{Error, ReportError};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct LivenessProber;

impl Default for LivenessProber {
    fn default() -> Self { Self }
}

impl LivenessProber {
    #[inline]
    pub async fn probe(self, proxy_server: &ProxyEndpoint) -> LivenessProberReport {
        let mut report = LivenessProberReport::default();
        let result = ProxyClient::new(Route::single(proxy_server.clone())).probe_liveness().await;

        match result {
            Ok(()) => {
                report.alive = true;
                report.error = None;
            }
            Err(source) => {
                report.alive = false;
                report.error = Some(Error::ConnectProxyServer { source }.into());
            }
        }

        report
    }
}

#[derive(Clone, Debug, Default)]
pub struct LivenessProberReport {
    pub alive: bool,
    pub error: Option<ReportError>,
}

impl LivenessProberReport {
    #[inline]
    #[must_use]
    pub const fn timeout() -> Self { Self { alive: false, error: Some(ReportError::Timeout) } }

    #[inline]
    #[must_use]
    pub const fn has_error(&self) -> bool { self.error.is_some() }
}
