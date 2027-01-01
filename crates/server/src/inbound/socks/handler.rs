use std::{collections::HashSet, net::SocketAddr, sync::Arc};

use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::Mutex,
};
use tunelo_base::authentication::AuthenticationManager;
use tunelo_protocol::socks::SocksVersion;
use tunelo_transport::Transport;

use crate::inbound::socks::{Error, v4, v5};

/// SOCKS inbound handler (CONNECT-only).
pub struct Handler<ClientStream, TransportStream> {
    service_v4: Option<v4::Handler<ClientStream, TransportStream>>,
    service_v5: Option<v5::Handler<ClientStream, TransportStream>>,
}

impl<ClientStream, TransportStream> Handler<ClientStream, TransportStream>
where
    ClientStream: Unpin + AsyncRead + AsyncWrite,
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    #[must_use]
    pub fn new(
        supported_versions: &HashSet<SocksVersion>,
        transport: Arc<Transport<TransportStream>>,
        authentication_manager: Arc<Mutex<AuthenticationManager>>,
    ) -> Self {
        let service_v4 = if supported_versions.contains(&SocksVersion::V4) {
            tracing::info!("SOCKS4a is supported");
            Some(v4::Handler::new(transport.clone(), authentication_manager.clone()))
        } else {
            None
        };

        let service_v5 = if supported_versions.contains(&SocksVersion::V5) {
            tracing::info!("SOCKS5 is supported");
            Some(v5::Handler::new(transport, authentication_manager))
        } else {
            None
        };

        Self { service_v4, service_v5 }
    }

    /// Handles a SOCKS connection by detecting version and dispatching.
    ///
    /// # Errors
    /// Returns an error if the SOCKS version is unsupported or if the handler
    /// fails.
    #[expect(
        clippy::future_not_send,
        reason = "Handler is designed for single-threaded execution; stream is not Send"
    )]
    pub async fn handle(
        &self,
        mut stream: ClientStream,
        peer_addr: SocketAddr,
    ) -> Result<(), Error> {
        use tokio::io::AsyncReadExt;
        match stream.read_u8().await {
            Ok(0x04) => match self.service_v4 {
                Some(ref service) => service.handle(stream, peer_addr).await,
                None => Err(Error::UnsupportedSocksVersion { version: SocksVersion::V4 }),
            },
            Ok(0x05) => match self.service_v5 {
                Some(ref service) => service.handle(stream, peer_addr).await,
                None => Err(Error::UnsupportedSocksVersion { version: SocksVersion::V5 }),
            },
            Ok(version) => {
                use tokio::io::AsyncWriteExt;
                let _unused = stream.shutdown().await;
                Err(Error::InvalidSocksVersion { version })
            }
            Err(source) => {
                tracing::debug!(
                    "Failed to get SOCKS version from host: {peer_addr}, error: {source:?}"
                );
                Err(Error::DetectSocksVersion { source, peer_addr })
            }
        }
    }

    #[must_use]
    pub fn supported_versions(&self) -> Vec<SocksVersion> {
        let mut versions = Vec::new();
        if self.service_v4.is_some() {
            versions.push(SocksVersion::V4);
        }
        if self.service_v5.is_some() {
            versions.push(SocksVersion::V5);
        }
        versions
    }
}

#[cfg(test)]
mod tests {}
