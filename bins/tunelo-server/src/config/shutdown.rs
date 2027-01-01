use std::time::Duration;

use serde::{Deserialize, Serialize};
use tunelo_server::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShutdownConfig {
    #[serde(default = "default_drain_timeout_ms")]
    pub drain_timeout_ms: u64,
}

const fn default_drain_timeout_ms() -> u64 { 30_000 }

impl Default for ShutdownConfig {
    fn default() -> Self { Self { drain_timeout_ms: default_drain_timeout_ms() } }
}

impl From<ShutdownConfig> for domain::ShutdownConfig {
    fn from(value: ShutdownConfig) -> Self {
        Self { drain_timeout: Duration::from_millis(value.drain_timeout_ms) }
    }
}
