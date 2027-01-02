mod activity;

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use tokio::io::{AsyncRead, AsyncWrite};

use self::activity::{ActivityIo, IdleClock};

/// Result of a bidirectional relay.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RelayReport {
    pub client_to_upstream: u64,
    pub upstream_to_client: u64,
}

#[derive(Debug)]
pub enum RelayError {
    Io { source: io::Error, report: RelayReport },
    IdleTimeout { timeout: Duration, report: RelayReport },
}

impl std::fmt::Display for RelayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { source, .. } => write!(f, "relay I/O error: {source}"),
            Self::IdleTimeout { timeout, .. } => {
                write!(f, "relay idle timeout after {}ms", timeout.as_millis())
            }
        }
    }
}

impl std::error::Error for RelayError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::IdleTimeout { .. } => None,
        }
    }
}

fn report(a_to_b: &AtomicU64, b_to_a: &AtomicU64) -> RelayReport {
    RelayReport {
        client_to_upstream: a_to_b.load(Ordering::Relaxed),
        upstream_to_client: b_to_a.load(Ordering::Relaxed),
    }
}

/// Relays data bidirectionally, closing the session when no data flows in
/// either direction for `idle_timeout`.
///
/// # Errors
///
/// Returns [`RelayError::IdleTimeout`] when the idle deadline expires, or
/// [`RelayError::Io`] on I/O failure.
pub async fn relay_with_idle_timeout<A, B>(
    a: &mut A,
    b: &mut B,
    idle_timeout: Duration,
) -> Result<RelayReport, RelayError>
where
    A: Unpin + AsyncRead + AsyncWrite + ?Sized,
    B: Unpin + AsyncRead + AsyncWrite + ?Sized,
{
    let now = tokio::time::Instant::now();
    let clock = Arc::new(IdleClock::new(now));
    let a_to_b = Arc::new(AtomicU64::new(0));
    let b_to_a = Arc::new(AtomicU64::new(0));
    let mut aw =
        ActivityIo { inner: a, clock: Arc::clone(&clock), bytes_read: Arc::clone(&a_to_b) };
    let mut bw =
        ActivityIo { inner: b, clock: Arc::clone(&clock), bytes_read: Arc::clone(&b_to_a) };

    let copy = tokio::io::copy_bidirectional(&mut aw, &mut bw);
    tokio::pin!(copy);

    let timer = tokio::time::sleep_until(now + idle_timeout);
    tokio::pin!(timer);

    loop {
        tokio::select! {
            res = &mut copy => {
                return match res {
                    Ok((client_to_upstream, upstream_to_client)) => Ok(RelayReport {
                        client_to_upstream,
                        upstream_to_client,
                    }),
                    Err(source) => Err(RelayError::Io { source, report: report(&a_to_b, &b_to_a) }),
                };
            }
            () = &mut timer => {
                let next = clock.last_activity() + idle_timeout;
                if next <= tokio::time::Instant::now() {
                    return Err(RelayError::IdleTimeout {
                        timeout: idle_timeout,
                        report: report(&a_to_b, &b_to_a),
                    });
                }
                timer.as_mut().reset(next);
            }
        }
    }
}
