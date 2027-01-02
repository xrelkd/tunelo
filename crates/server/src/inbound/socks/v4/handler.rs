use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::Arc,
};

use snafu::ResultExt as _;
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    sync::Mutex,
};
use tunelo_base::HostAddress;
use tunelo_filter::{AclFilter, FilterAction};
use tunelo_protocol::socks::v4::{Command, Reply, Request};
use tunelo_transport::Transport;

use crate::{
    authentication::AuthenticationManager,
    inbound::socks::{Error, error},
};

/// SOCKS4/4a CONNECT-only inbound handler.
pub struct Handler<TransportStream> {
    transport: Arc<Transport<TransportStream>>,
    _authentication_manager: Arc<Mutex<AuthenticationManager>>,
    destination_acl: AclFilter,
}

impl<TransportStream> Handler<TransportStream>
where
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    pub const fn new(
        transport: Arc<Transport<TransportStream>>,
        authentication_manager: Arc<Mutex<AuthenticationManager>>,
        destination_acl: AclFilter,
    ) -> Self {
        Self { transport, _authentication_manager: authentication_manager, destination_acl }
    }

    /// Handles a SOCKS4 connection request.
    ///
    /// # Errors
    /// Returns an error if request parsing or upstream connect/relay fails.
    pub async fn handle<ClientStream>(
        &self,
        mut stream: ClientStream,
        peer_addr: SocketAddr,
    ) -> Result<(), Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        tracing::info!("Receive request from {peer_addr}");

        let request =
            Request::from_payload_reader(&mut stream).await.context(error::ParseRequestSnafu)?;

        match request.command {
            Command::TcpConnect => {
                let remote_host = request.destination_socket.as_ref();

                if self.destination_acl.check_host_address(remote_host) == FilterAction::Deny {
                    tracing::warn!(
                        peer = %peer_addr,
                        host = %remote_host,
                        reason = "destination_filter",
                        "destination denied"
                    );
                    let reply = Reply::rejected(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));
                    let _unused =
                        stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                    stream.shutdown().await.context(error::ShutdownSnafu)?;
                    return Err(Error::DestinationDenied { host: remote_host.clone() });
                }

                let (remote_socket, remote_addr) = match self.transport.connect(remote_host).await {
                    Ok((socket, addr)) => {
                        tracing::info!("Remote host {} is connected", remote_host);
                        let remote_addr = match addr {
                            HostAddress::Socket(SocketAddr::V4(addr)) => addr,
                            HostAddress::Socket(_) | HostAddress::DomainName { .. } => {
                                SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)
                            }
                        };
                        (socket, remote_addr)
                    }
                    Err(source) => {
                        let reply = Reply::unreachable(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));
                        let _ = stream
                            .write(&reply.into_bytes())
                            .await
                            .context(error::WriteStreamSnafu)?;
                        stream.shutdown().await.context(error::ShutdownSnafu)?;
                        return Err(Error::ConnectRemoteHost { source, host: remote_host.clone() });
                    }
                };

                let reply = Reply::granted(remote_addr);
                let _ = stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;

                let _report = self
                    .transport
                    .relay(stream, remote_socket, None)
                    .await
                    .context(error::RelayStreamSnafu)?;
                Ok(())
            }
            Command::TcpBind => {
                let reply = Reply::rejected(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));
                let _ = stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                stream.shutdown().await.context(error::ShutdownSnafu)?;
                Err(Error::UnsupportedCommand { command: request.command.into() })
            }
        }
    }
}
