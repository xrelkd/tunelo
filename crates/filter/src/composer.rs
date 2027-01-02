#[cfg(test)]
mod tests;

use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use crate::{FilterAction, HostFilter};

#[derive(Default)]
pub struct ComposerFilter {
    filters: Vec<Arc<dyn HostFilter>>,
}

impl ComposerFilter {
    #[inline]
    #[must_use]
    pub fn new() -> Self { Self::default() }

    #[inline]
    pub fn add_filter(&mut self, filter: Arc<dyn HostFilter>) { self.filters.push(filter); }

    #[inline]
    fn filter<F: FnMut(&Arc<dyn HostFilter>) -> bool>(&self, predictor: F) -> FilterAction {
        if self.filters.iter().any(predictor) {
            return FilterAction::Deny;
        }
        FilterAction::Allow
    }

    #[inline]
    #[must_use]
    pub fn destruct(self) -> Vec<Arc<dyn HostFilter>> { self.filters }
}

impl HostFilter for ComposerFilter {
    #[inline]
    fn filter_port(&self, port: u16) -> FilterAction {
        self.filter(|filter| filter.filter_port(port) == FilterAction::Deny)
    }

    #[inline]
    fn filter_hostname(&self, hostname: &str) -> FilterAction {
        self.filter(|filter| filter.filter_hostname(hostname) == FilterAction::Deny)
    }

    #[inline]
    fn filter_address(&self, addr: &IpAddr) -> FilterAction {
        self.filter(|filter| filter.filter_address(addr) == FilterAction::Deny)
    }

    #[inline]
    fn filter_socket(&self, socket: &SocketAddr) -> FilterAction {
        self.filter(|filter| filter.filter_socket(socket) == FilterAction::Deny)
    }

    #[inline]
    fn filter_host(&self, host: &str, port: u16) -> FilterAction {
        self.filter(|filter| filter.filter_host(host, port) == FilterAction::Deny)
    }
}
