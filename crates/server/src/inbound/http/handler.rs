use std::{net::SocketAddr, sync::Arc};

use bytes::BytesMut;
use http::{Method, StatusCode};
use snafu::ResultExt;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::Mutex,
};
use tunelo_base::authentication::AuthenticationManager;
use tunelo_protocol::http as proto_http;
use tunelo_transport::Transport;

use crate::inbound::http::{Error, error};

const INITIAL_BUF_SIZE: usize = 256;
const BUF_ADDITIONAL_SIZE: usize = 128;
const MAX_HEADER_BUF_SIZE: usize = 10240;

/// HTTP proxy inbound handler (session orchestration).
pub struct Handler<ClientStream, TransportStream> {
    transport: Arc<Transport<TransportStream>>,
    _authentication_manager: Arc<Mutex<AuthenticationManager>>,
    _client: std::marker::PhantomData<fn(ClientStream)>,
}

impl<ClientStream, TransportStream> Handler<ClientStream, TransportStream>
where
    ClientStream: Unpin + AsyncRead + AsyncWrite,
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    pub const fn new(
        transport: Arc<Transport<TransportStream>>,
        authentication_manager: Arc<Mutex<AuthenticationManager>>,
    ) -> Self {
        Self {
            transport,
            _authentication_manager: authentication_manager,
            _client: std::marker::PhantomData,
        }
    }

    /// Handles an inbound HTTP proxy connection.
    ///
    /// # Errors
    ///
    /// Returns an error when request parsing, upstream connect, or relay fails.
    pub async fn handle(
        &self,
        mut client_stream: ClientStream,
        _client_addr: SocketAddr,
    ) -> Result<(), Error> {
        let mut buf = BytesMut::with_capacity(INITIAL_BUF_SIZE);
        let msg = loop {
            let _n = client_stream.read_buf(&mut buf).await.context(error::ReadBufSnafu)?;
            match proto_http::parse_request(&mut buf) {
                Ok(Some(msg)) => break msg,
                Ok(None) => {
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
    async fn shutdown_with_status(
        mut stream: ClientStream,
        status_code: StatusCode,
    ) -> Result<(), Error> {
        let _unused = stream
            .write(proto_http::status_line(status_code).as_bytes())
            .await
            .context(error::WriteStreamSnafu)?;
        stream.shutdown().await.context(error::ShutdownSnafu)?;
        Ok(())
    }
}
