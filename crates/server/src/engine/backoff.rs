use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackoffStrategy {
    Exponential { factor: u32 },
}

impl Default for BackoffStrategy {
    fn default() -> Self { Self::Exponential { factor: 2 } }
}

#[derive(Clone, Debug)]
pub struct Backoff {
    initial: Duration,
    max: Duration,
    current: Duration,
    strategy: BackoffStrategy,
}

impl Backoff {
    #[must_use]
    pub const fn new(initial: Duration, max: Duration, strategy: BackoffStrategy) -> Self {
        Self { initial, max, current: initial, strategy }
    }

    #[must_use]
    pub const fn exponential(initial: Duration, max: Duration) -> Self {
        Self::new(initial, max, BackoffStrategy::Exponential { factor: 2 })
    }

    pub const fn reset(&mut self) { self.current = self.initial; }

    pub fn next_delay(&mut self) -> Duration {
        let delay = self.current;
        self.current = self.increased(delay);
        delay
    }

    fn increased(&self, delay: Duration) -> Duration {
        let next = match self.strategy {
            BackoffStrategy::Exponential { factor } => delay.saturating_mul(factor),
        };
        next.min(self.max)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Backoff, BackoffStrategy};

    #[test]
    fn exponential_backoff_caps_at_max() {
        let mut backoff = Backoff::new(
            Duration::from_millis(50),
            Duration::from_millis(200),
            BackoffStrategy::default(),
        );
        assert_eq!(backoff.next_delay(), Duration::from_millis(50));
        assert_eq!(backoff.next_delay(), Duration::from_millis(100));
        assert_eq!(backoff.next_delay(), Duration::from_millis(200));
        assert_eq!(backoff.next_delay(), Duration::from_millis(200));
    }

    #[test]
    fn reset_restores_initial_delay() {
        let mut backoff = Backoff::exponential(Duration::from_millis(50), Duration::from_secs(1));
        let _ = backoff.next_delay();
        let _ = backoff.next_delay();
        backoff.reset();
        assert_eq!(backoff.next_delay(), Duration::from_millis(50));
    }
}
