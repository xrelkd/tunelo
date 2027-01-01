use std::{path::PathBuf, time::Duration};

use tunelo_base::common::{HostAddress, ProxyHost};

/// Domain task configuration (no serde). Binaries handle deserialization.
#[derive(Clone, Debug)]
pub struct CheckTaskConfig {
    pub targets: Vec<TargetConfig>,
    pub probes: Vec<ProbeConfig>,
    pub execution: ExecutionConfig,
    pub output: OutputConfig,
}

#[derive(Clone, Debug)]
pub enum TargetConfig {
    Uri(ProxyHost),
    File(PathBuf),
}

#[derive(Clone, Debug)]
pub enum ProbeConfig {
    Liveness,
    Basic { target: HostAddress },
    Http { method: HttpMethodConfig, url: String, expect_status: u16 },
}

#[derive(Clone, Copy, Debug)]
pub enum HttpMethodConfig {
    Get,
    Head,
    Delete,
}

#[derive(Clone, Debug)]
pub struct ExecutionConfig {
    pub max_concurrency: usize,
    pub per_probe_timeout: Duration,
    pub per_target_timeout: Option<Duration>,
    pub retries: u32,
    pub backoff: Duration,
}

impl Default for ExecutionConfig {
    fn default() -> Self {
        Self {
            max_concurrency: 64,
            per_probe_timeout: Duration::from_millis(3000),
            per_target_timeout: Some(Duration::from_millis(10_000)),
            retries: 0,
            backoff: Duration::from_millis(200),
        }
    }
}

#[derive(Clone, Debug)]
pub struct OutputConfig {
    pub format: OutputFormat,
    pub path: Option<PathBuf>,
    pub include_failures: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self { format: OutputFormat::Table, path: None, include_failures: true }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum OutputFormat {
    Table,
    Jsonl,
    SummaryJson,
}
