use snafu::ResultExt;
use tokio::io::AsyncWriteExt;
use tunelo_base::common::{HostAddress, ProxyHost};
use tunelo_client::ProxyStream;

use crate::{Error, ReportError, error};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BasicProberReport {
    pub destination_reachable: bool,
    pub destination: Option<HostAddress>,
    pub error: Option<ReportError>,
}

impl BasicProberReport {
    #[inline]
    #[must_use]
    pub const fn timeout(destination: HostAddress) -> Self {
        Self {
            destination_reachable: false,
            destination: Some(destination),
            error: Some(ReportError::Timeout),
        }
    }

    #[inline]
    #[must_use]
    pub const fn has_error(&self) -> bool { self.error.is_some() }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct BasicProber {
    destination: HostAddress,
}

impl BasicProber {
    #[inline]
    #[must_use]
    pub const fn new(destination: HostAddress) -> Self { Self { destination } }

    /// Probes the given proxy server.
    ///
    /// # Errors
    ///
    /// Returns an error if connection fails or shutdown fails.
    #[inline]
    pub async fn probe(
        self,
        proxy_server: &ProxyHost,
        report: &mut BasicProberReport,
    ) -> Result<(), Error> {
        report.destination = Some(self.destination.clone());
        let stream = ProxyStream::connect_with_proxy(proxy_server, &self.destination)
            .await
            .context(error::ConnectProxyServerSnafu)?;

        report.destination_reachable = true;

        stream.into_inner().shutdown().await.context(error::ShutdownSnafu)?;

        Ok(())
    }

    #[inline]
    #[must_use]
    pub const fn destination(&self) -> &HostAddress { &self.destination }
}
