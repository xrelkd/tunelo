use std::time::Duration;

use serde::{Deserialize, Serialize};
use tunelo_server::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TimeoutsConfig {
    #[serde(default = "default_connect_timeout_ms")]
    pub connect_timeout_ms: u64,
    #[serde(default = "default_idle_timeout_ms")]
    pub idle_timeout_ms: u64,
}

const fn default_connect_timeout_ms() -> u64 { 10_000 }

const fn default_idle_timeout_ms() -> u64 { 300_000 }

impl Default for TimeoutsConfig {
    fn default() -> Self {
        Self {
            connect_timeout_ms: default_connect_timeout_ms(),
            idle_timeout_ms: default_idle_timeout_ms(),
        }
    }
}

impl TimeoutsConfig {
    pub fn try_into_domain(self) -> Result<domain::TimeoutsConfig, String> {
        if self.connect_timeout_ms == 0 {
            return Err("server.timeouts.connect_timeout_ms must be > 0".to_owned());
        }
        if self.idle_timeout_ms == 0 {
            return Err("server.timeouts.idle_timeout_ms must be > 0".to_owned());
        }
        Ok(domain::TimeoutsConfig {
            connect: Duration::from_millis(self.connect_timeout_ms),
            idle: Duration::from_millis(self.idle_timeout_ms),
        })
    }
}
