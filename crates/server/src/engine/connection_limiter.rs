use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{config as domain, engine::event::ListenerId};

#[derive(Clone, Debug)]
pub struct ConnectionLimiter {
    global: Arc<Semaphore>,
    max_connections: usize,
    per_listener: Vec<Option<ListenerLimit>>,
}

#[derive(Clone, Debug)]
struct ListenerLimit {
    semaphore: Arc<Semaphore>,
    max_connections: usize,
}

#[derive(Debug)]
pub struct ConnectionPermit {
    _global: OwnedSemaphorePermit,
    _listener: Option<OwnedSemaphorePermit>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionLimitKind {
    Global,
    Listener,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConnectionLimitError {
    pub kind: ConnectionLimitKind,
    pub max_connections: usize,
}

impl ConnectionLimiter {
    #[must_use]
    pub fn new(config: &domain::LimitsConfig, listener_count: usize) -> Self {
        let global = Arc::new(Semaphore::new(config.max_connections));
        let per_listener = (0..listener_count)
            .map(|_| {
                config.max_connections_per_listener.map(|max_connections| ListenerLimit {
                    semaphore: Arc::new(Semaphore::new(max_connections)),
                    max_connections,
                })
            })
            .collect();

        Self { global, max_connections: config.max_connections, per_listener }
    }

    /// Tries to acquire a connection permit for `listener`.
    ///
    /// # Errors
    ///
    /// Returns [`ConnectionLimitError`] when the global or per-listener limit
    /// is exhausted.
    pub fn try_acquire(
        &self,
        ListenerId(listener): ListenerId,
    ) -> Result<ConnectionPermit, ConnectionLimitError> {
        let global =
            Arc::clone(&self.global).try_acquire_owned().map_err(|_| ConnectionLimitError {
                kind: ConnectionLimitKind::Global,
                max_connections: self.max_connections,
            })?;

        let listener_permit = match self.per_listener.get(listener).and_then(Clone::clone) {
            Some(limit) => {
                let permit =
                    limit.semaphore.try_acquire_owned().map_err(|_| ConnectionLimitError {
                        kind: ConnectionLimitKind::Listener,
                        max_connections: limit.max_connections,
                    });
                match permit {
                    Ok(permit) => Some(permit),
                    Err(err) => {
                        drop(global);
                        return Err(err);
                    }
                }
            }
            None => None,
        };

        Ok(ConnectionPermit { _global: global, _listener: listener_permit })
    }
}

#[cfg(test)]
mod tests {
    use super::ConnectionLimiter;
    use crate::{
        config::LimitsConfig,
        engine::{connection_limiter::ConnectionLimitKind, event::ListenerId},
    };

    #[test]
    fn global_limit_is_enforced() {
        let limiter = ConnectionLimiter::new(
            &LimitsConfig { max_connections: 1, max_connections_per_listener: None },
            1,
        );
        let _permit = limiter.try_acquire(ListenerId(0)).expect("first acquire");
        let err = limiter.try_acquire(ListenerId(0)).expect_err("limit reached");
        assert_eq!(err.kind, ConnectionLimitKind::Global);
        assert_eq!(err.max_connections, 1);
    }

    #[test]
    fn per_listener_limit_is_enforced() {
        let limiter = ConnectionLimiter::new(
            &LimitsConfig { max_connections: 10, max_connections_per_listener: Some(1) },
            2,
        );
        let _permit = limiter.try_acquire(ListenerId(0)).expect("first acquire");
        let err = limiter.try_acquire(ListenerId(0)).expect_err("listener limit reached");
        assert_eq!(err.kind, ConnectionLimitKind::Listener);
        assert_eq!(err.max_connections, 1);

        // other listener still has capacity
        let _other = limiter.try_acquire(ListenerId(1)).expect("other listener");
    }

    #[test]
    fn permit_release_frees_capacity() {
        let limiter = ConnectionLimiter::new(
            &LimitsConfig { max_connections: 1, max_connections_per_listener: None },
            1,
        );
        let permit = limiter.try_acquire(ListenerId(0)).expect("first acquire");
        drop(permit);
        let _permit2 = limiter.try_acquire(ListenerId(0)).expect("capacity released");
    }
}
