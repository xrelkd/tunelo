use serde::{Deserialize, Serialize};
use tunelo_base::ProxyEndpoint;
use tunelo_server::config as domain;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UpstreamConfig {
    #[serde(default)]
    pub mode: UpstreamMode,
    #[serde(default)]
    pub chain: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum UpstreamMode {
    #[default]
    Direct,
    Chain,
}

impl UpstreamConfig {
    /// Validates and converts to domain config.
    pub fn try_into_domain(self) -> Result<domain::UpstreamConfig, String> {
        match self.mode {
            UpstreamMode::Direct => {
                Ok(domain::UpstreamConfig { mode: domain::UpstreamMode::Direct, chain: Vec::new() })
            }
            UpstreamMode::Chain => {
                if self.chain.is_empty() {
                    return Err("upstream.mode=chain but chain is empty".to_owned());
                }
                let mut hosts = Vec::with_capacity(self.chain.len());
                for uri in &self.chain {
                    let host: ProxyEndpoint = uri
                        .parse()
                        .map_err(|e| format!("invalid upstream proxy URI `{uri}`: {e}"))?;
                    hosts.push(host);
                }
                Ok(domain::UpstreamConfig { mode: domain::UpstreamMode::Chain, chain: hosts })
            }
        }
    }
}
