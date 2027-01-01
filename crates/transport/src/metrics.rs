use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone, Debug)]
pub struct TransportMetrics {
    relay: Counter,
    client: Counter,
    remote: Counter,
}

#[derive(Clone, Debug)]
pub struct Counter {
    current: Arc<AtomicUsize>,
    accumulated: Arc<AtomicUsize>,
}

impl Counter {
    #[inline]
    #[must_use]
    pub fn new(n: usize) -> Self {
        let current = Arc::new(AtomicUsize::new(n));
        let accumulated = Arc::new(AtomicUsize::new(n));
        Self { current, accumulated }
    }

    #[inline]
    #[must_use]
    pub fn zero() -> Self { Self::new(0) }

    #[inline]
    pub fn increase(&self) -> usize {
        let _unused = self.accumulated.fetch_add(1, Ordering::SeqCst);
        self.current.fetch_add(1, Ordering::SeqCst)
    }

    #[inline]
    pub fn decrease(&self) -> usize { self.current.fetch_sub(1, Ordering::SeqCst) }

    #[inline]
    #[must_use]
    pub fn current(&self) -> usize { self.current.load(Ordering::Acquire) }

    #[inline]
    #[must_use]
    pub fn accumulated(&self) -> usize { self.accumulated.load(Ordering::Acquire) }
}

pub struct CounterHelper(Counter);

impl CounterHelper {
    #[inline]
    pub fn count(counter: Counter) -> (Self, usize) {
        let prev = counter.increase();
        (Self(counter), prev)
    }
}

impl Drop for CounterHelper {
    fn drop(&mut self) { let _unused = self.0.decrease(); }
}

impl Default for TransportMetrics {
    fn default() -> Self {
        Self { relay: Counter::zero(), client: Counter::zero(), remote: Counter::zero() }
    }
}

impl TransportMetrics {
    #[inline]
    #[must_use]
    pub fn new() -> Self { Self::default() }

    #[inline]
    #[must_use]
    pub fn current_relay(&self) -> usize { self.relay.current() }

    #[inline]
    #[must_use]
    pub fn accumulated_relay(&self) -> usize { self.relay.accumulated() }

    #[inline]
    #[must_use]
    pub fn current_client(&self) -> usize { self.client.current() }

    #[inline]
    #[must_use]
    pub fn accumulated_client(&self) -> usize { self.client.accumulated() }

    #[inline]
    #[must_use]
    pub fn current_remote(&self) -> usize { self.remote.current() }

    #[inline]
    #[must_use]
    pub fn accumulated_remote(&self) -> usize { self.remote.accumulated() }

    #[inline]
    #[must_use]
    pub fn count_relay(&self) -> (CounterHelper, usize) { CounterHelper::count(self.relay.clone()) }

    #[inline]
    #[must_use]
    pub fn count_client(&self) -> (CounterHelper, usize) {
        CounterHelper::count(self.client.clone())
    }

    #[inline]
    #[must_use]
    pub fn count_remote(&self) -> (CounterHelper, usize) {
        CounterHelper::count(self.remote.clone())
    }
}

impl fmt::Display for TransportMetrics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "client: {}/{}, relay: {}/{}, remote: {}/{}",
            self.current_client(),
            self.accumulated_client(),
            self.current_relay(),
            self.accumulated_relay(),
            self.current_remote(),
            self.accumulated_remote(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Counter, CounterHelper, TransportMetrics};

    #[test]
    fn counter_tracks_current_and_accumulated() {
        let counter = Counter::zero();

        let (_guard1, prev1) = CounterHelper::count(counter.clone());
        assert_eq!(prev1, 0);
        assert_eq!(counter.current(), 1);
        assert_eq!(counter.accumulated(), 1);

        let (guard2, prev2) = CounterHelper::count(counter.clone());
        assert_eq!(prev2, 1);
        assert_eq!(counter.current(), 2);
        assert_eq!(counter.accumulated(), 2);

        drop(guard2);
        assert_eq!(counter.current(), 1);
        assert_eq!(counter.accumulated(), 2);
    }

    #[test]
    fn transport_metrics_counters_are_independent() {
        let metrics = TransportMetrics::new();
        let (_client, _) = metrics.count_client();
        let (_relay, _) = metrics.count_relay();
        let (_remote, _) = metrics.count_remote();

        assert_eq!(metrics.current_client(), 1);
        assert_eq!(metrics.current_relay(), 1);
        assert_eq!(metrics.current_remote(), 1);
        assert_eq!(metrics.accumulated_client(), 1);
        assert_eq!(metrics.accumulated_relay(), 1);
        assert_eq!(metrics.accumulated_remote(), 1);
    }
}
