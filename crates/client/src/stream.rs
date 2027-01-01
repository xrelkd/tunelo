use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// A stream connected through a proxy route.
///
/// The inner stream has already completed the proxy handshake.
#[derive(Debug)]
pub struct ProxiedStream<S> {
    pub(crate) inner: S,
}

impl<S> ProxiedStream<S> {
    /// Returns the underlying stream.
    #[must_use]
    pub fn into_inner(self) -> S { self.inner }
}

impl<S> AsRef<S> for ProxiedStream<S> {
    fn as_ref(&self) -> &S { &self.inner }
}

impl<S> AsMut<S> for ProxiedStream<S> {
    fn as_mut(&mut self) -> &mut S { &mut self.inner }
}

impl<S> AsyncRead for ProxiedStream<S>
where
    S: AsyncRead + Unpin,
{
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S> AsyncWrite for ProxiedStream<S>
where
    S: AsyncWrite + Unpin,
{
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}
