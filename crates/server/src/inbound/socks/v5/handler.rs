use std::{net::SocketAddr, sync::Arc};

use snafu::ResultExt as _;
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    sync::Mutex,
};
use tunelo_base::HostAddress;
use tunelo_filter::{AclFilter, FilterAction};
use tunelo_protocol::socks::{
    Address,
    v5::{
        Command, HandshakeReply, HandshakeRequest, Method, Reply, Request,
        UserPasswordHandshakeReply, UserPasswordHandshakeRequest,
    },
};
use tunelo_transport::Transport;

use crate::{
    authentication::{Authentication, AuthenticationManager},
    inbound::socks::{Error, error},
};

/// SOCKS5 CONNECT-only inbound handler.
pub struct Handler<TransportStream> {
    authentication_manager: Arc<Mutex<AuthenticationManager>>,
    transport: Arc<Transport<TransportStream>>,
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
        Self { authentication_manager, transport, destination_acl }
    }

    /// Handles a SOCKS5 proxy connection (CONNECT only).
    ///
    /// # Errors
    ///
    /// Returns an error when handshake/request parsing, auth, connect, or relay
    /// fails.
    pub async fn handle<ClientStream>(
        &self,
        mut stream: ClientStream,
        client_addr: SocketAddr,
    ) -> Result<(), Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        self.handshake(&mut stream, client_addr).await?;

        let request = Request::from_reader(&mut stream).await.context(error::ParseRequestSnafu)?;

        match request.command {
            Command::TcpConnect => {
                let remote_host: &HostAddress = request.destination_socket.as_ref();

                if self.destination_acl.check_host_address(remote_host) == FilterAction::Deny {
                    tracing::warn!(
                        peer = %client_addr,
                        host = %remote_host,
                        reason = "destination_filter",
                        "destination denied"
                    );
                    let reply = Reply::not_allowed(request.address_type());
                    let _unused =
                        stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                    stream.flush().await.context(error::FlushStreamSnafu)?;
                    stream.shutdown().await.context(error::ShutdownSnafu)?;
                    return Err(Error::DestinationDenied { host: remote_host.clone() });
                }

                let (remote_socket, remote_addr) = match self.transport.connect(remote_host).await {
                    Ok((socket, addr)) => {
                        tracing::info!("Remote host {} is connected", remote_host);
                        (socket, addr)
                    }
                    Err(source) => {
                        let reply = Reply::unreachable(request.address_type());
                        let _ = stream
                            .write(&reply.into_bytes())
                            .await
                            .context(error::WriteStreamSnafu)?;
                        stream.flush().await.context(error::FlushStreamSnafu)?;
                        stream.shutdown().await.context(error::ShutdownSnafu)?;
                        return Err(Error::ConnectRemoteHost { source, host: remote_host.clone() });
                    }
                };

                let reply = Reply::success(Address::empty_ipv4());
                let _ = stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;

                let _report = self
                    .transport
                    .relay(
                        stream,
                        remote_socket,
                        Some(Box::new(move || {
                            tracing::info!("Remote host {remote_addr} is disconnected");
                        })),
                    )
                    .await
                    .context(error::RelayStreamSnafu)?;
                Ok(())
            }
            Command::TcpBind | Command::UdpAssociate => {
                let reply = Reply::not_supported(request.address_type());
                let _ = stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                stream.flush().await.context(error::FlushStreamSnafu)?;
                stream.shutdown().await.context(error::ShutdownSnafu)?;
                Err(Error::UnsupportedCommand { command: request.command.into() })
            }
        }
    }

    async fn handshake<ClientStream>(
        &self,
        client: &mut ClientStream,
        client_addr: SocketAddr,
    ) -> Result<(), Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        let req = HandshakeRequest::from_payload_reader(client)
            .await
            .context(error::ParseHandshakeRequestSnafu)?;
        tracing::debug!("Received {req:?}");

        let selected_method =
            self.authentication_manager.lock().await.supported_method(&client_addr);
        let supported_method = match selected_method {
            crate::authentication::AuthenticationMethod::NoAuthentication => {
                Method::NoAuthentication
            }
            crate::authentication::AuthenticationMethod::UsernamePassword => {
                Method::UsernamePassword
            }
        };

        if !req.contains_method(supported_method) {
            let reply = HandshakeReply::new(Method::NotAcceptable);
            let _unused =
                client.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
            return Err(Error::UnsupportedMethod { method: supported_method });
        }

        let reply = HandshakeReply::new(supported_method);
        let _unused = client.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;

        match supported_method {
            Method::NoAuthentication => {}
            Method::UsernamePassword => {
                let request = UserPasswordHandshakeRequest::from_reader(client)
                    .await
                    .context(error::ParseHandshakeRequestSnafu)?;

                tracing::info!(
                    "Received authentication from user: {}",
                    String::from_utf8_lossy(&request.user_name)
                );
                let auth_passed = {
                    let handler = self.authentication_manager.lock().await;
                    let auth = Authentication::UsernamePassword {
                        user_name: request.user_name.clone(),
                        password: request.password.clone(),
                    };
                    handler.authenticate(auth)
                };

                if !auth_passed {
                    let reply = UserPasswordHandshakeReply::failure();
                    let _unused =
                        client.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                    return Err(Error::AuthenticationFailed);
                }

                let reply = UserPasswordHandshakeReply::success();
                let _unused =
                    client.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
            }
            _ => {
                return Err(Error::UnsupportedMethod { method: supported_method });
            }
        }

        Ok(())
    }
}
