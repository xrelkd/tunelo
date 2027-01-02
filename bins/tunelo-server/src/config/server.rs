use serde::{Deserialize, Serialize};

use crate::config::{
    limits::LimitsConfig,
    listener::{HttpListenerConfig, ListenerConfig, SocksListenerConfig},
    shutdown::ShutdownConfig,
    timeouts::TimeoutsConfig,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServerSection {
    #[serde(default)]
    pub shutdown: ShutdownConfig,
    #[serde(default)]
    pub limits: LimitsConfig,
    #[serde(default)]
    pub timeouts: TimeoutsConfig,
    #[serde(default = "default_listeners")]
    pub listeners: Vec<ListenerConfig>,
}

fn default_listeners() -> Vec<ListenerConfig> {
    vec![
        ListenerConfig::Socks(SocksListenerConfig::default()),
        ListenerConfig::Http(HttpListenerConfig::default()),
    ]
}

impl Default for ServerSection {
    fn default() -> Self {
        Self {
            shutdown: ShutdownConfig::default(),
            limits: LimitsConfig::default(),
            timeouts: TimeoutsConfig::default(),
            listeners: default_listeners(),
        }
    }
}
