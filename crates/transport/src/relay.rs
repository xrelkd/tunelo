/// Result of a bidirectional relay.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RelayReport {
    pub client_to_upstream: u64,
    pub upstream_to_client: u64,
}
