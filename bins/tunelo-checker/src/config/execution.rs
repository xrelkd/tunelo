use std::time::Duration;

use serde::{Deserialize, Serialize};
use tunelo_checker::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionConfig {
    #[serde(default = "default_max_concurrency")]
    pub max_concurrency: usize,
    #[serde(default = "default_per_probe_timeout_ms")]
    pub per_probe_timeout_ms: u64,
    #[serde(default)]
    pub per_target_timeout_ms: Option<u64>,
    #[serde(default)]
    pub retries: u32,
    #[serde(default = "default_backoff_ms")]
    pub backoff_ms: u64,
}

const fn default_max_concurrency() -> usize { 64 }
const fn default_per_probe_timeout_ms() -> u64 { 3000 }
const fn default_backoff_ms() -> u64 { 200 }

impl Default for ExecutionConfig {
    fn default() -> Self {
        Self {
            max_concurrency: default_max_concurrency(),
            per_probe_timeout_ms: default_per_probe_timeout_ms(),
            per_target_timeout_ms: Some(10_000),
            retries: 0,
            backoff_ms: default_backoff_ms(),
        }
    }
}

impl From<ExecutionConfig> for domain::ExecutionConfig {
    fn from(value: ExecutionConfig) -> Self {
        Self {
            max_concurrency: value.max_concurrency,
            per_probe_timeout: Duration::from_millis(value.per_probe_timeout_ms),
            per_target_timeout: value.per_target_timeout_ms.map(Duration::from_millis),
            retries: value.retries,
            backoff: Duration::from_millis(value.backoff_ms),
        }
    }
}
