mod execution;
mod output;
mod probe;
mod target;

use serde::{Deserialize, Serialize};
use tunelo_checker::config as domain;

pub use self::{
    execution::ExecutionConfig, output::OutputConfig, probe::ProbeConfig, target::TargetConfig,
};

pub const DEFAULT_TASK_YAML: &[u8] = include_bytes!("template/check-task.yaml");

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckTaskConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub targets: Vec<TargetConfig>,
    #[serde(default = "default_probes")]
    pub probes: Vec<ProbeConfig>,
    #[serde(default)]
    pub execution: ExecutionConfig,
    #[serde(default)]
    pub output: OutputConfig,
}

const fn default_version() -> u32 { 1 }

fn default_probes() -> Vec<ProbeConfig> { vec![ProbeConfig::Liveness] }

impl Default for CheckTaskConfig {
    fn default() -> Self {
        serde_yaml::from_slice(DEFAULT_TASK_YAML).expect("embedded default task yaml must be valid")
    }
}

impl From<CheckTaskConfig> for domain::CheckTaskConfig {
    fn from(value: CheckTaskConfig) -> Self {
        Self {
            targets: value.targets.into_iter().map(Into::into).collect(),
            probes: value.probes.into_iter().map(Into::into).collect(),
            execution: value.execution.into(),
            output: value.output.into(),
        }
    }
}

#[cfg(test)]
mod tests;
