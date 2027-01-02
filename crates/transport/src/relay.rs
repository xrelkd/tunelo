use std::{
    io,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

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

struct ActivityIo<'a, T: ?Sized> {
    inner: &'a mut T,
    last: Arc<Mutex<tokio::time::Instant>>,
    bytes_read: Arc<AtomicU64>,
}

impl<T: AsyncRead + Unpin + ?Sized> AsyncRead for ActivityIo<'_, T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let this = self.get_mut();
        let res = Pin::new(&mut *this.inner).poll_read(cx, buf);
        let read = buf.filled().len().saturating_sub(before);
        if read > 0 {
            let _: u64 = this.bytes_read.fetch_add(read as u64, Ordering::Relaxed);
            if let Ok(mut last) = this.last.lock() {
                *last = tokio::time::Instant::now();
            }
        }
        res
    }
}

impl<T: AsyncWrite + Unpin + ?Sized> AsyncWrite for ActivityIo<'_, T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let res = Pin::new(&mut *this.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = &res
            && *n > 0
            && let Ok(mut last) = this.last.lock()
        {
            *last = tokio::time::Instant::now();
        }
        res
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        Pin::new(&mut *this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        Pin::new(&mut *this.inner).poll_shutdown(cx)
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
    let last = Arc::new(Mutex::new(tokio::time::Instant::now()));
    let a_to_b = Arc::new(AtomicU64::new(0));
    let b_to_a = Arc::new(AtomicU64::new(0));
    let mut aw = ActivityIo { inner: a, last: Arc::clone(&last), bytes_read: Arc::clone(&a_to_b) };
    let mut bw = ActivityIo { inner: b, last: Arc::clone(&last), bytes_read: Arc::clone(&b_to_a) };

    let copy = tokio::io::copy_bidirectional(&mut aw, &mut bw);
    tokio::pin!(copy);

    let deadline = tokio::time::Instant::now() + idle_timeout;
    let timer = tokio::time::sleep_until(deadline);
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
                let last_seen = match last.lock() {
                    Ok(guard) => *guard,
                    Err(poisoned) => *poisoned.into_inner(),
                };
                let next = last_seen + idle_timeout;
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
