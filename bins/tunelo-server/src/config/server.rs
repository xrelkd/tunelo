use serde::{Deserialize, Serialize};

use super::{listener::ListenerConfig, shutdown::ShutdownConfig};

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
        ListenerConfig::Socks(super::listener::SocksListenerConfig::default()),
        ListenerConfig::Http(super::listener::HttpListenerConfig::default()),
    ]
}

impl Default for ServerSection {
    fn default() -> Self {
        Self { shutdown: ShutdownConfig::default(), listeners: default_listeners() }
    }
}
