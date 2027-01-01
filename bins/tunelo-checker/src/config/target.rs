use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tunelo_base::ProxyEndpoint;
use tunelo_checker::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TargetConfig {
    Uri {
        #[serde(deserialize_with = "de_proxy_host", serialize_with = "ser_proxy_host")]
        uri: ProxyEndpoint,
    },
    File {
        file: PathBuf,
    },
}

fn de_proxy_host<'de, D>(deserializer: D) -> Result<ProxyEndpoint, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    s.parse().map_err(serde::de::Error::custom)
}

fn ser_proxy_host<S>(value: &ProxyEndpoint, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&value.to_string())
}

impl From<TargetConfig> for domain::TargetConfig {
    fn from(value: TargetConfig) -> Self {
        match value {
            TargetConfig::Uri { uri } => Self::Uri(uri),
            TargetConfig::File { file } => Self::File(file),
        }
    }
}
