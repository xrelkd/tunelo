use serde::{Deserialize, Serialize};

use crate::config::{
    listener::{HttpListenerConfig, ListenerConfig, SocksListenerConfig},
    shutdown::ShutdownConfig,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServerSection {
    #[serde(default)]
    pub shutdown: ShutdownConfig,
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
        Self { shutdown: ShutdownConfig::default(), listeners: default_listeners() }
    }
}
