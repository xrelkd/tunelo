use std::{path::PathBuf, time::Duration};

use serde::{Deserialize, Serialize};
use tunelo_base::HostAddress;
use tunelo_checker::{CheckOptions, HttpMethod};

pub const DEFAULT_JOB_YAML: &[u8] = include_bytes!("template/default-config.yaml");

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub targets: Vec<TargetEntry>,
    #[serde(default)]
    pub probes: Vec<ProbeEntry>,
    #[serde(default)]
    pub options: JobOptions,
    #[serde(default)]
    pub output: OutputConfig,
}

const fn default_version() -> u32 { 1 }

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TargetEntry {
    Uri(String),
    File { file: PathBuf },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProbeEntry {
    TcpConnect,
    TcpThroughProxy {
        #[serde(deserialize_with = "de_host", serialize_with = "ser_host")]
        destination: HostAddress,
    },
    HttpThroughProxy {
        #[serde(default)]
        method: HttpMethodConfig,
        url: String,
        #[serde(default = "default_status")]
        expected_status: u16,
    },
}

const fn default_status() -> u16 { 200 }

fn de_host<'de, D>(deserializer: D) -> Result<HostAddress, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    s.parse().map_err(serde::de::Error::custom)
}

fn ser_host<S>(value: &HostAddress, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&value.to_string())
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethodConfig {
    #[default]
    Get,
    Head,
    Delete,
}

impl From<HttpMethodConfig> for HttpMethod {
    fn from(value: HttpMethodConfig) -> Self {
        match value {
            HttpMethodConfig::Get => Self::Get,
            HttpMethodConfig::Head => Self::Head,
            HttpMethodConfig::Delete => Self::Delete,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobOptions {
    #[serde(default = "default_concurrency")]
    pub concurrency: usize,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default)]
    pub retries: u32,
    #[serde(default = "default_backoff_ms")]
    pub backoff_ms: u64,
}

const fn default_concurrency() -> usize { 64 }
const fn default_timeout_ms() -> u64 { 3000 }
const fn default_backoff_ms() -> u64 { 200 }

impl Default for JobOptions {
    fn default() -> Self {
        Self {
            concurrency: default_concurrency(),
            timeout_ms: default_timeout_ms(),
            retries: 0,
            backoff_ms: default_backoff_ms(),
        }
    }
}

impl From<JobOptions> for CheckOptions {
    fn from(value: JobOptions) -> Self {
        Self {
            concurrency: value.concurrency,
            per_probe_timeout: Some(Duration::from_millis(value.timeout_ms)),
            retries: value.retries,
            backoff: Duration::from_millis(value.backoff_ms),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutputConfig {
    #[serde(default)]
    pub format: OutputFormat,
    #[serde(default)]
    pub path: Option<PathBuf>,
}

impl Default for OutputConfig {
    fn default() -> Self { Self { format: OutputFormat::Table, path: None } }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    #[default]
    Table,
    Json,
    Jsonl,
}
