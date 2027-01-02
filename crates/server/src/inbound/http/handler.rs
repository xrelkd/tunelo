use std::{net::SocketAddr, sync::Arc};

use bytes::BytesMut;
use http::{Method, StatusCode};
use snafu::ResultExt as _;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::Mutex,
};
use tunelo_filter::{AclFilter, FilterAction};
use tunelo_protocol::http as proto_http;
use tunelo_transport::Transport;

use crate::{
    authentication::AuthenticationManager,
    inbound::http::{Error, error},
};

const INITIAL_BUF_SIZE: usize = 256;
const BUF_ADDITIONAL_SIZE: usize = 128;
const MAX_HEADER_BUF_SIZE: usize = 10240;

/// HTTP proxy inbound handler (session orchestration).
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

    /// Handles an inbound HTTP proxy connection.
    ///
    /// # Errors
    ///
    /// Returns an error when request parsing, upstream connect, or relay fails.
    pub async fn handle<ClientStream>(
        &self,
        mut client_stream: ClientStream,
        _client_addr: SocketAddr,
    ) -> Result<(), Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        let mut buf = BytesMut::with_capacity(INITIAL_BUF_SIZE);
        let msg = loop {
            let n = client_stream.read_buf(&mut buf).await.context(error::ReadBufSnafu)?;
            match proto_http::parse_request(&mut buf) {
                Ok(Some(msg)) => break msg,
                Ok(None) => {
                    if n == 0 {
                        Self::shutdown_with_status(client_stream, StatusCode::BAD_REQUEST).await?;
                        return Err(Error::UnexpectedEof);
                    }
                    if !buf.is_empty() && buf.capacity() < MAX_HEADER_BUF_SIZE {
                        let additional_size = std::cmp::min(
                            BUF_ADDITIONAL_SIZE,
                            MAX_HEADER_BUF_SIZE - buf.capacity(),
                        );
                        buf.reserve(additional_size);
                        continue;
                    }
                    Self::shutdown_with_status(client_stream, StatusCode::BAD_REQUEST).await?;
                    return Err(Error::RequestTooLarge);
                }
                Err(source) => {
                    Self::shutdown_with_status(client_stream, StatusCode::BAD_REQUEST).await?;
                    return Err(Error::ParseRequest { source });
                }
            }
        };

        let Some(remote_host) = msg.host_address() else {
            Self::shutdown_with_status(client_stream, StatusCode::NOT_FOUND).await?;
            return Err(Error::NoHostProvided);
        };

        if self.destination_acl.check_host_address(&remote_host) == FilterAction::Deny {
            tracing::warn!(host = %remote_host, reason = "destination_filter", "destination denied");
            Self::shutdown_with_status(client_stream, StatusCode::FORBIDDEN).await?;
            return Err(Error::DestinationDenied { host: remote_host });
        }

        let (remote_socket, _remote_addr) = match self.transport.connect(&remote_host).await {
            Ok((mut remote_socket, addr)) => {
                match msg.method {
                    Method::CONNECT => {
                        let _n = client_stream
                            .write(proto_http::CONNECT_ESTABLISHED)
                            .await
                            .context(error::WriteStreamSnafu)?;
                    }
                    _ => {
                        let _n = remote_socket.write(msg.header_buf.as_ref()).await;
                    }
                }
                (remote_socket, addr)
            }
            Err(source) => {
                return Err(Error::ConnectRemoteHost {
                    host: remote_host,
                    source: Box::new(source),
                });
            }
        };

        let on_finished = Box::new(move || {
            tracing::info!("Remote host {} is disconnected", remote_host.to_string());
        });
        let _report = self
            .transport
            .relay(client_stream, remote_socket, Some(on_finished))
            .await
            .context(error::RelayStreamSnafu)?;

        Ok(())
    }

    #[inline]
    async fn shutdown_with_status<ClientStream>(
        mut stream: ClientStream,
        status_code: StatusCode,
    ) -> Result<(), Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        let _unused = stream
            .write(proto_http::status_line(status_code).as_bytes())
            .await
            .context(error::WriteStreamSnafu)?;
        stream.shutdown().await.context(error::ShutdownSnafu)?;
        Ok(())
    }
}
