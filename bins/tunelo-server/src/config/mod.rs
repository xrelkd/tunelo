mod acl;
mod limits;
mod listener;
mod server;
mod shutdown;
mod timeouts;
mod upstream;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
pub use tunelo_cli_common::logging::LogConfig;
use tunelo_server::config as domain;

pub use self::{server::ServerSection, upstream::UpstreamConfig};

pub const DEFAULT_SERVER_YAML: &[u8] = include_bytes!("template/server.yaml");

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub log: LogConfig,
    #[serde(default)]
    pub server: ServerSection,
    /// Optional upstream proxy chain. Omit for direct connections.
    #[serde(default)]
    pub upstream: Option<UpstreamConfig>,
    #[serde(default)]
    pub acl: acl::AclConfig,
}

impl Default for Config {
    fn default() -> Self {
        serde_yaml::from_slice(DEFAULT_SERVER_YAML)
            .expect("embedded default server yaml must be valid")
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, tunelo_cli_common::error::ConfigError> {
        tunelo_cli_common::config::load_yaml(path)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.server.listeners.is_empty() {
            return Err("no listeners configured".to_owned());
        }
        // listen conflict check
        let mut seen = std::collections::HashSet::new();
        for l in &self.server.listeners {
            l.validate()?;
            let addr = l.listen();
            if !seen.insert(addr) {
                return Err(format!("duplicate listen address: {addr}"));
            }
        }
        // upstream validation (when configured, must contain at least one proxy
        // endpoint)
        if let Some(upstream) = &self.upstream {
            drop(upstream.clone().try_into_domain()?);
        }
        // basic timeout/limit sanity
        if self.server.shutdown.drain_timeout_ms == 0 {
            return Err("server.shutdown.drain_timeout_ms must be > 0".to_owned());
        }
        let _: domain::LimitsConfig = self.server.limits.clone().try_into_domain()?;
        let _: domain::TimeoutsConfig = self.server.timeouts.clone().try_into_domain()?;
        drop(self.acl.clone().try_into_domain()?);
        Ok(())
    }

    pub fn try_into_domain(self) -> Result<domain::ServerConfig, String> {
        self.validate()?;
        let upstream = self.upstream.map(UpstreamConfig::try_into_domain).transpose()?;
        Ok(domain::ServerConfig {
            shutdown: self.server.shutdown.into(),
            listeners: self.server.listeners.into_iter().map(Into::into).collect(),
            upstream,
            limits: self.server.limits.try_into_domain()?,
            timeouts: self.server.timeouts.try_into_domain()?,
            acl: self.acl.try_into_domain()?,
        })
    }
}

pub fn default_system_path() -> PathBuf { PathBuf::from("/etc/tunelo/server.yaml") }

pub fn user_compat_path() -> Option<PathBuf> {
    tunelo_cli_common::config::home_dir().map(|h| h.join(".config/tunelo/tunelo-server.yaml"))
}

pub fn resolve_config_path(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Some(p) = std::env::var_os("TUNELO_SERVER_CONFIG") {
        return PathBuf::from(p);
    }
    let system = default_system_path();
    if system.exists() {
        return system;
    }
    if let Some(user) = user_compat_path()
        && user.exists()
    {
        return user;
    }
    if std::env::var_os("USER").is_some_and(|u| u == "root") {
        system
    } else {
        user_compat_path().unwrap_or(system)
    }
}
