use snafu::ResultExt;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tunelo_base::HostAddress;
use tunelo_protocol::socks::{
    Address,
    v4::{Command, Reply, ReplyField, Request},
};

use crate::handshake::{Handshake, HandshakeError, error};

impl<Stream> Handshake<Stream>
where
    Stream: Unpin + Send + Sync + AsyncRead + AsyncWrite,
{
    async fn handshake_socks_v4(
        &mut self,
        command: Command,
        destination_socket: &HostAddress,
        id: Option<&[u8]>,
    ) -> Result<(), HandshakeError> {
        let id = id.map_or_else(Vec::new, <[u8]>::to_vec);

        let destination_socket = Address::from(destination_socket.clone());
        let req = Request { command, destination_socket, id: id.clone() };

        let _unused =
            self.stream.write(&req.into_bytes()).await.context(error::WriteStreamSnafu)?;

        let reply =
            Reply::from_reader(&mut self.stream).await.context(error::ParseSocks4ReplySnafu)?;
        match reply.reply {
            ReplyField::Granted => Ok(()),
            ReplyField::Rejected => Err(HandshakeError::ProxyRejected),
            ReplyField::Unreachable => Err(HandshakeError::HostUnreachable),
            ReplyField::InvalidId => Err(HandshakeError::InvalidSocks4aId),
        }
    }

    /// Initiates a `SOCKS4a` TCP connect handshake.
    ///
    /// # Errors
    ///
    /// Returns an error if the handshake fails.
    #[inline]
    pub async fn handshake_socks_v4_tcp_connect(
        &mut self,
        destination_socket: &HostAddress,
        id: Option<&[u8]>,
    ) -> Result<(), HandshakeError> {
        self.handshake_socks_v4(Command::TcpConnect, destination_socket, id).await
    }
}
