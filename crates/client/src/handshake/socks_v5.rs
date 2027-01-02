use snafu::ResultExt;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tunelo_base::HostAddress;
use tunelo_protocol::socks::{
    Address,
    v5::{
        Command, HandshakeReply, HandshakeRequest, Method, Reply, ReplyField, Request,
        UserPasswordHandshakeReply, UserPasswordHandshakeRequest, UserPasswordStatus,
    },
};

use crate::handshake::{Handshake, HandshakeError, error};

impl<Stream> Handshake<Stream>
where
    Stream: Unpin + Send + Sync + AsyncRead + AsyncWrite,
{
    async fn handshake_socks_v5(
        &mut self,
        command: Command,
        destination_socket: &HostAddress,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<HostAddress, HandshakeError> {
        let method = if username.is_some() && password.is_some() {
            Method::UsernamePassword
        } else {
            Method::NoAuthentication
        };

        let handshake_request = HandshakeRequest::new(vec![method]);
        let _unused = self
            .stream
            .write(&handshake_request.to_bytes())
            .await
            .context(error::WriteStreamSnafu)?;

        let handshake_reply = HandshakeReply::from_reader(&mut self.stream)
            .await
            .context(error::ParseSocks5ReplySnafu)?;

        if handshake_reply.method != method {
            return Err(HandshakeError::UnsupportedSocksMethod { method });
        }

        if method == Method::UsernamePassword {
            let username = username
                .expect("username is present when method is UsernamePassword")
                .as_bytes()
                .to_vec();
            let password = password
                .expect("password is present when method is UsernamePassword")
                .as_bytes()
                .to_vec();

            let req = UserPasswordHandshakeRequest::new(username, password)
                .context(error::BuildSocks5RequestSnafu)?;
            let _unused =
                self.stream.write(&req.into_bytes()).await.context(error::WriteStreamSnafu)?;
            let reply = UserPasswordHandshakeReply::from_reader(&mut self.stream)
                .await
                .context(error::ParseSocks5ReplySnafu)?;
            if reply.status != UserPasswordStatus::Success {
                return Err(HandshakeError::AuthenticationFailed);
            }
        }

        let destination_socket = Address::from(destination_socket.clone());
        let req = Request { command, destination_socket };

        let _unused =
            self.stream.write(&req.into_bytes()).await.context(error::WriteStreamSnafu)?;

        let reply =
            Reply::from_reader(&mut self.stream).await.context(error::ParseSocks5ReplySnafu)?;
        if reply.reply != ReplyField::Success {
            return Err(HandshakeError::HostUnreachable);
        }

        Ok(reply.bind_socket.into())
    }

    /// Initiates a SOCKS5 TCP connect handshake.
    ///
    /// # Errors
    ///
    /// Returns an error if the handshake fails.
    #[inline]
    pub async fn handshake_socks_v5_tcp_connect(
        &mut self,
        destination_socket: &HostAddress,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<HostAddress, HandshakeError> {
        self.handshake_socks_v5(Command::TcpConnect, destination_socket, username, password).await
    }
}
