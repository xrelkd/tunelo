#[cfg(test)]
mod tests;

use std::{
    io,
    net::SocketAddr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use snafu::ResultExt as _;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, ReadBuf},
    sync::Mutex,
};
use tunelo_filter::{AclFilter, FilterAction};
use tunelo_transport::Transport;

use crate::{
    authentication::AuthenticationManager,
    config::InboundProtocol,
    inbound::{self, http, socks},
};

/// Unified inbound proxy handler.
///
/// Dispatches a connection to `SOCKS4a`, `SOCKS5`, or HTTP proxy handling based
/// on the first byte and the listener's enabled protocol set.
pub struct Handler<TransportStream> {
    listener_name: String,
    socks_v4: Option<socks::v4::Handler<TransportStream>>,
    socks_v5: Option<socks::v5::Handler<TransportStream>>,
    http: Option<http::Handler<TransportStream>>,
    client_acl: AclFilter,
}

/// Builder for [`Handler`].
pub struct HandlerBuilder<TransportStream> {
    pub listener_name: String,
    pub protocols: Vec<InboundProtocol>,
    pub transport: Arc<Transport<TransportStream>>,
    pub authentication_manager: Arc<Mutex<AuthenticationManager>>,
    pub client_acl: AclFilter,
    pub destination_acl: AclFilter,
}

impl<TransportStream> HandlerBuilder<TransportStream>
where
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    #[must_use]
    pub fn build(self) -> Handler<TransportStream> {
        let Self {
            listener_name,
            protocols,
            transport,
            authentication_manager,
            client_acl,
            destination_acl,
        } = self;
        let has = |p: InboundProtocol| protocols.contains(&p);

        let socks_v4 = has(InboundProtocol::Socks4a).then(|| {
            tracing::info!("SOCKS4a is enabled");
            socks::v4::Handler::new(
                transport.clone(),
                authentication_manager.clone(),
                destination_acl.clone(),
            )
        });
        let socks_v5 = has(InboundProtocol::Socks5).then(|| {
            tracing::info!("SOCKS5 is enabled");
            socks::v5::Handler::new(
                transport.clone(),
                authentication_manager.clone(),
                destination_acl.clone(),
            )
        });
        let http = has(InboundProtocol::Http).then(|| {
            tracing::info!("HTTP proxy is enabled");
            http::Handler::new(transport, authentication_manager, destination_acl)
        });

        Handler { listener_name, socks_v4, socks_v5, http, client_acl }
    }
}

impl<TransportStream> Handler<TransportStream>
where
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    /// Handles an inbound connection by detecting protocol from the first byte.
    ///
    /// # Errors
    ///
    /// Returns an error when protocol detection fails or the selected protocol
    /// handler fails.
    pub async fn handle<ClientStream>(
        &self,
        mut stream: ClientStream,
        peer_addr: SocketAddr,
    ) -> Result<(), inbound::Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        if self.client_acl.check_client_ip(peer_addr.ip()) == FilterAction::Deny {
            tracing::warn!(
                listener = %self.listener_name,
                peer = %peer_addr,
                reason = "client_acl",
                "connection denied"
            );
            return inbound::error::ClientDeniedSnafu { peer_addr }.fail();
        }

        let byte = {
            let mut buffer = [0u8; 1];
            let received_bytes = stream
                .read(&mut buffer)
                .await
                .context(inbound::error::DetectProtocolSnafu { peer_addr })?;
            if received_bytes == 0 {
                return inbound::error::EmptyConnectionSnafu { peer_addr }.fail();
            }
            buffer[0]
        };
        match byte {
            0x04 => {
                let Some(service) = &self.socks_v4 else {
                    return inbound::error::ProtocolNotEnabledSnafu {
                        listener: self.listener_name.clone(),
                        peer_addr,
                        protocol: InboundProtocol::Socks4a.as_str(),
                    }
                    .fail();
                };
                // Version byte already consumed; v4 handler expects payload
                // after version.
                service.handle(stream, peer_addr).await.map_err(inbound::Error::from)
            }
            0x05 => {
                let Some(service) = &self.socks_v5 else {
                    return inbound::error::ProtocolNotEnabledSnafu {
                        listener: self.listener_name.clone(),
                        peer_addr,
                        protocol: InboundProtocol::Socks5.as_str(),
                    }
                    .fail();
                };
                // Version byte already consumed; v5 handler expects payload
                // after version.
                service.handle(stream, peer_addr).await.map_err(inbound::Error::from)
            }
            byte if byte.is_ascii_alphabetic() => {
                let Some(service) = &self.http else {
                    return inbound::error::ProtocolNotEnabledSnafu {
                        listener: self.listener_name.clone(),
                        peer_addr,
                        protocol: InboundProtocol::Http.as_str(),
                    }
                    .fail();
                };
                // Put the consumed byte back: HTTP handler expects the full
                // request line.
                let prefixed = PrefixedStream::new(byte, stream);
                service.handle(prefixed, peer_addr).await.map_err(inbound::Error::from)
            }
            byte => inbound::error::UnsupportedProtocolSnafu { peer_addr, byte }.fail(),
        }
    }
}

struct PrefixedStream<S> {
    prefix: Option<u8>,
    inner: S,
}

impl<S> PrefixedStream<S> {
    const fn new(prefix: u8, inner: S) -> Self { Self { prefix: Some(prefix), inner } }
}

impl<S> AsyncRead for PrefixedStream<S>
where
    S: AsyncRead + Unpin,
{
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if let Some(byte) = self.prefix.take() {
            if buf.remaining() == 0 {
                self.prefix = Some(byte);
                return Poll::Pending;
            }
            buf.put_slice(&[byte]);
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S> AsyncWrite for PrefixedStream<S>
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
