use std::time::Duration;

#[derive(Clone, Debug)]
pub struct CheckOptions {
    pub concurrency: usize,
    pub per_probe_timeout: Option<Duration>,
    pub retries: u32,
    pub backoff: Duration,
}

impl Default for CheckOptions {
    fn default() -> Self {
        Self {
            concurrency: 64,
            per_probe_timeout: Some(Duration::from_secs(3)),
            retries: 0,
            backoff: Duration::from_millis(200),
        }
    }
}
