use std::{collections::HashSet, net::SocketAddr, sync::Arc};

use snafu::ResultExt;
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    sync::{Mutex, mpsc},
};
use tunelo_base::{
    authentication::{Authentication, AuthenticationManager},
    common::HostAddress,
};
use tunelo_protocol::socks::{
    Address,
    v5::{
        Command, HandshakeReply, HandshakeRequest, Method, Reply, Request,
        UserPasswordHandshakeReply, UserPasswordHandshakeRequest,
    },
};
use tunelo_transport::Transport;

use crate::service::socks::{Error, error};

pub struct Service<ClientStream, TransportStream> {
    authentication_manager: Arc<Mutex<AuthenticationManager>>,
    transport: Arc<Transport<TransportStream>>,
    udp_associate_stream_tx: Option<Mutex<mpsc::Sender<(ClientStream, HostAddress)>>>,
    supported_commands: HashSet<Command>,
}

impl<ClientStream, TransportStream> Service<ClientStream, TransportStream>
where
    ClientStream: Unpin + AsyncRead + AsyncWrite,
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    pub fn new(
        transport: Arc<Transport<TransportStream>>,
        authentication_manager: Arc<Mutex<AuthenticationManager>>,
        enable_tcp_connect: bool,
        enable_tcp_bind: bool,
        udp_associate_stream_tx: Option<Mutex<mpsc::Sender<(ClientStream, HostAddress)>>>,
    ) -> Self {
        let supported_commands = {
            let mut commands = HashSet::new();
            if enable_tcp_connect {
                tracing::info!("SOCKS5: TCP Connect is supported.");
                let _unused = commands.insert(Command::TcpConnect);
            }

            if enable_tcp_bind {
                tracing::info!("SOCKS: TCP Bind is note supported yet.");
                // FIXME TCP Bind is not supported yet
                // info!("SOCKS: TCP Bind is supported.");
                // commands.insert(Command::TcpBind);
            }

            if udp_associate_stream_tx.is_some() {
                tracing::info!("SOCKS5: UDP Associate is supported.");
                let _unused = commands.insert(Command::UdpAssociate);
            }

            if commands.is_empty() {
                tracing::warn!("No SOCKS5 command is supported.");
            }
            commands
        };

        Self { authentication_manager, transport, udp_associate_stream_tx, supported_commands }
    }

    #[inline]
    pub fn is_supported_command(&self, command: Command) -> bool {
        self.supported_commands.contains(&command)
    }

    /// Handles a SOCKS5 proxy connection.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Handshake fails
    /// - Cannot parse request ([`Error::ParseRequest`])
    /// - Unsupported command ([`Error::UnsupportedCommand`])
    /// - Cannot write/flush stream ([`Error::WriteStream`],
    ///   [`Error::FlushStream`])
    /// - Cannot relay stream ([`Error::RelayStream`])
    /// - Cannot connect to remote host ([`Error::ConnectRemoteHost`])
    pub async fn handle(
        &self,
        mut stream: ClientStream,
        client_addr: SocketAddr,
    ) -> Result<(), Error> {
        self.handshake(&mut stream, client_addr).await?;

        let request = {
            let req = Request::from_reader(&mut stream).await.context(error::ParseRequestSnafu)?;

            // check if we support this SOCKS5 command
            if !self.is_supported_command(req.command) {
                let reply = Reply::not_supported(req.address_type());

                tracing::debug!(
                    "Command {:?} is not supported, close connection {}",
                    req.command,
                    client_addr,
                );
                let _ = stream.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                stream.flush().await.context(error::FlushStreamSnafu)?;
                stream.shutdown().await.context(error::ShutdownSnafu)?;

                return Err(Error::UnsupportedCommand { command: req.command.into() });
            }

            req
        };

        match request.command {
            Command::TcpConnect => {
                let remote_host: &HostAddress = request.destination_socket.as_ref();

                let (remote_socket, remote_addr) = match self.transport.connect(remote_host).await {
                    Ok((socket, addr)) => {
                        tracing::info!("Remote host {} is connected", remote_host.to_string());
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

                self.transport
                    .relay(
                        stream,
                        remote_socket,
                        Some(Box::new(move || {
                            tracing::info!(
                                "Remote host {} is disconnected",
                                remote_addr.to_string()
                            );
                        })),
                    )
                    .await
                    .context(error::RelayStreamSnafu)?;

                Ok(())
            }
            Command::UdpAssociate => match self.udp_associate_stream_tx {
                Some(ref tx) => {
                    let target_addr: HostAddress = request.destination_socket.into();
                    let _unused = tx.lock().await.send((stream, target_addr)).await;
                    Ok(())
                }
                None => unreachable!(),
            },
            Command::TcpBind => {
                //
                todo!()
            }
        }
    }

    async fn handshake(
        &self,
        client: &mut ClientStream,
        client_addr: SocketAddr,
    ) -> Result<(), Error> {
        let req = HandshakeRequest::from_reader(client)
            .await
            .context(error::ParseHandshakeRequestSnafu)?;
        tracing::debug!("Received {:?}", req);

        let supported_method: Method =
            self.authentication_manager.lock().await.supported_method(&client_addr).into();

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

                // check authentication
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
                    let () = client.flush().await.context(error::FlushStreamSnafu)?;

                    tracing::warn!(
                        "Invalid authentication from user: {}",
                        String::from_utf8_lossy(&request.user_name)
                    );

                    client.shutdown().await.context(error::ShutdownSnafu)?;
                    return Err(Error::AccessDenied {
                        user_name: request.user_name,
                        password: request.password,
                    });
                }

                let reply = UserPasswordHandshakeReply::success();
                let _unused =
                    client.write(&reply.into_bytes()).await.context(error::WriteStreamSnafu)?;
                let () = client.flush().await.context(error::FlushStreamSnafu)?;
            }
            Method::GSSAPI => {
                // TODO
                client.shutdown().await.context(error::ShutdownSnafu)?;
                return Err(Error::UnsupportedMethod { method: Method::GSSAPI });
            }
            Method::NotAcceptable => unreachable!(),
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {}
