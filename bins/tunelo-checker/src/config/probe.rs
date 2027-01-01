use serde::{Deserialize, Serialize};
use tunelo_base::common::HostAddress;
use tunelo_checker::config as domain;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProbeConfig {
    Liveness,
    Basic {
        #[serde(deserialize_with = "de_host", serialize_with = "ser_host")]
        target: HostAddress,
    },
    Http {
        method: HttpMethodConfig,
        url: String,
        expect_status: u16,
    },
}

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

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethodConfig {
    Get,
    Head,
    Delete,
}

impl From<ProbeConfig> for domain::ProbeConfig {
    fn from(value: ProbeConfig) -> Self {
        match value {
            ProbeConfig::Liveness => Self::Liveness,
            ProbeConfig::Basic { target } => Self::Basic { target },
            ProbeConfig::Http { method, url, expect_status } => {
                Self::Http { method: method.into(), url, expect_status }
            }
        }
    }
}

impl From<HttpMethodConfig> for domain::HttpMethodConfig {
    fn from(value: HttpMethodConfig) -> Self {
        match value {
            HttpMethodConfig::Get => Self::Get,
            HttpMethodConfig::Head => Self::Head,
            HttpMethodConfig::Delete => Self::Delete,
        }
    }
}
