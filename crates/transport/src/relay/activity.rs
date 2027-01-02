use std::{
    io,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

pub(super) struct IdleClock {
    base: tokio::time::Instant,
    last_nanos: AtomicU64,
}

impl IdleClock {
    pub(super) const fn new(now: tokio::time::Instant) -> Self {
        Self { base: now, last_nanos: AtomicU64::new(0) }
    }

    pub(super) fn mark_active(&self) {
        let nanos = duration_nanos_u64(self.base.elapsed());
        self.last_nanos.store(nanos, Ordering::Relaxed);
    }

    pub(super) fn last_activity(&self) -> tokio::time::Instant {
        let nanos = self.last_nanos.load(Ordering::Relaxed);
        self.base + Duration::from_nanos(nanos)
    }
}

pub(super) struct ActivityIo<'a, T: ?Sized> {
    pub(super) inner: &'a mut T,
    pub(super) clock: Arc<IdleClock>,
    pub(super) bytes_read: Arc<AtomicU64>,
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
            this.clock.mark_active();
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
        {
            this.clock.mark_active();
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

fn duration_nanos_u64(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}
