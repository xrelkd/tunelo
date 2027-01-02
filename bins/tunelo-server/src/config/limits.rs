use serde::{Deserialize, Serialize};
use tunelo_server::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LimitsConfig {
    #[serde(default = "default_max_connections")]
    pub max_connections: usize,
    #[serde(default)]
    pub max_connections_per_listener: Option<usize>,
}

const fn default_max_connections() -> usize { 1024 }

impl Default for LimitsConfig {
    fn default() -> Self {
        Self { max_connections: default_max_connections(), max_connections_per_listener: None }
    }
}

impl LimitsConfig {
    pub fn try_into_domain(self) -> Result<domain::LimitsConfig, String> {
        if self.max_connections == 0 {
            return Err("server.limits.max_connections must be > 0".to_owned());
        }
        if let Some(per_listener) = self.max_connections_per_listener
            && per_listener == 0
        {
            return Err("server.limits.max_connections_per_listener must be > 0".to_owned());
        }
        Ok(domain::LimitsConfig {
            max_connections: self.max_connections,
            max_connections_per_listener: self.max_connections_per_listener,
        })
    }
}
