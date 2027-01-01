use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};
use tunelo_base::common::{HostAddress, ProxyHost};

use crate::{Error, ProxyStream};

/// Builder for [`ProxyClient`].
#[derive(Clone, Debug, Default)]
pub struct ClientBuilder {
    connect_timeout: Option<Duration>,
}

impl ClientBuilder {
    #[must_use]
    pub fn new() -> Self { Self::default() }

    #[must_use]
    pub const fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    #[must_use]
    pub const fn build(self, route: ProxyRoute) -> ProxyClient {
        ProxyClient { route, connect_timeout: self.connect_timeout }
    }
}

/// Proxy route selection.
#[derive(Clone, Debug)]
pub enum ProxyRoute {
    Single(ProxyHost),
    Chain(Vec<ProxyHost>),
}

impl ProxyRoute {
    #[must_use]
    pub const fn single(proxy: ProxyHost) -> Self { Self::Single(proxy) }

    #[must_use]
    pub const fn chain(proxies: Vec<ProxyHost>) -> Self { Self::Chain(proxies) }
}

/// A small, stable-facing proxy client for establishing TCP streams through
/// proxies.
#[derive(Clone, Debug)]
pub struct ProxyClient {
    route: ProxyRoute,
    connect_timeout: Option<Duration>,
}

impl ProxyClient {
    #[must_use]
    pub fn builder() -> ClientBuilder { ClientBuilder::new() }

    /// Connects to `target` through the configured proxy route.
    ///
    /// # Errors
    ///
    /// Returns an error if the proxy connection or handshake fails.
    pub async fn connect_tcp(&self, target: HostAddress) -> Result<ProxyTcpStream, Error> {
        let fut = async {
            match &self.route {
                ProxyRoute::Single(proxy) => ProxyStream::connect_with_proxy(proxy, &target).await,
                ProxyRoute::Chain(chain) => {
                    ProxyStream::connect_with_proxy_chain(chain.clone(), &target).await
                }
            }
        };

        let stream = match self.connect_timeout {
            Some(timeout) => {
                tokio::time::timeout(timeout, fut).await.map_err(|_| Error::Timeout)??
            }
            None => fut.await?,
        };

        Ok(ProxyTcpStream { inner: stream.into_inner() })
    }
}

/// A TCP stream connected through a proxy.
#[derive(Debug)]
pub struct ProxyTcpStream {
    inner: TcpStream,
}

impl ProxyTcpStream {
    #[must_use]
    pub fn into_inner(self) -> TcpStream { self.inner }
}

impl AsRef<TcpStream> for ProxyTcpStream {
    fn as_ref(&self) -> &TcpStream { &self.inner }
}

impl AsMut<TcpStream> for ProxyTcpStream {
    fn as_mut(&mut self) -> &mut TcpStream { &mut self.inner }
}

impl AsyncRead for ProxyTcpStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for ProxyTcpStream {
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
