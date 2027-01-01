use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tunelo_checker::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutputConfig {
    #[serde(default = "default_format")]
    pub format: OutputFormat,
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub include_failures: bool,
}

const fn default_format() -> OutputFormat { OutputFormat::Table }
const fn default_true() -> bool { true }

impl Default for OutputConfig {
    fn default() -> Self { Self { format: default_format(), path: None, include_failures: true } }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    Table,
    Jsonl,
    SummaryJson,
}

impl From<OutputConfig> for domain::OutputConfig {
    fn from(value: OutputConfig) -> Self {
        Self {
            format: value.format.into(),
            path: value.path,
            include_failures: value.include_failures,
        }
    }
}

impl From<OutputFormat> for domain::OutputFormat {
    fn from(value: OutputFormat) -> Self {
        match value {
            OutputFormat::Table => Self::Table,
            OutputFormat::Jsonl => Self::Jsonl,
            OutputFormat::SummaryJson => Self::SummaryJson,
        }
    }
}
