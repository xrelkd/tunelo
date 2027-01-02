use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use tunelo_base::ProxyEndpoint;
use tunelo_server::config as domain;

/// Upstream proxy configuration.
///
/// When configured, inbound connections are forwarded through the given proxy
/// chain instead of connecting to the target directly.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UpstreamConfig {
    /// Ordered upstream proxy URIs, e.g. `"socks5://127.0.0.1:9001"`.
    ///
    /// The server connects to `chain[0]`, then asks it to reach `chain[1]`, ...
    /// and finally asks the last proxy to reach the target requested by the
    /// inbound client.
    #[serde(default)]
    pub chain: Vec<String>,
}

impl UpstreamConfig {
    /// Validates and converts to domain config.
    ///
    /// # Errors
    ///
    /// Returns an error when the chain is empty or any proxy URI is invalid.
    pub fn try_into_domain(self) -> Result<domain::UpstreamConfig, String> {
        if self.chain.is_empty() {
            return Err("upstream is configured but upstream.chain is empty; remove `upstream` \
                        for direct connections, or add at least one proxy endpoint"
                .to_owned());
        }

        let mut proxies = Vec::with_capacity(self.chain.len());
        let mut seen = HashSet::new();
        for uri in &self.chain {
            let endpoint: ProxyEndpoint =
                uri.parse().map_err(|e| format!("invalid upstream proxy URI `{uri}`: {e}"))?;
            if !seen.insert(endpoint.clone()) {
                return Err(format!(
                    "duplicate upstream proxy endpoint `{endpoint}` in upstream.chain; repeated \
                     proxy paths are not allowed, please remove the duplicate and reconfigure \
                     upstream.chain"
                ));
            }
            proxies.push(endpoint);
        }
        Ok(domain::UpstreamConfig { proxies })
    }
}
