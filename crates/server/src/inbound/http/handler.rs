use std::{net::SocketAddr, sync::Arc};

use bytes::BytesMut;
use http::{Method, StatusCode};
use snafu::ResultExt as _;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tunelo_filter::{AclFilter, FilterAction};
use tunelo_protocol::http as proto_http;
use tunelo_transport::Transport;

use crate::{
    authentication::{Authentication, AuthenticationManager},
    inbound::http::{Error, error},
};

const INITIAL_BUF_SIZE: usize = 256;
const BUF_ADDITIONAL_SIZE: usize = 128;
const MAX_HEADER_BUF_SIZE: usize = 10240;

/// HTTP proxy inbound handler (session orchestration).
pub struct Handler<TransportStream> {
    transport: Arc<Transport<TransportStream>>,
    authentication_manager: Arc<AuthenticationManager>,
    destination_acl: AclFilter,
}

impl<TransportStream> Handler<TransportStream>
where
    TransportStream: Unpin + AsyncRead + AsyncWrite,
{
    #[must_use]
    pub const fn new(
        transport: Arc<Transport<TransportStream>>,
        authentication_manager: Arc<AuthenticationManager>,
        destination_acl: AclFilter,
    ) -> Self {
        Self { transport, authentication_manager, destination_acl }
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

        if self.authentication_manager.is_required() {
            let authorized = proto_http::parse_basic_proxy_authorization(&msg.headers).is_some_and(
                |(user_name, password)| {
                    self.authentication_manager
                        .authenticate(Authentication::UsernamePassword { user_name, password })
                },
            );
            if !authorized {
                Self::shutdown_with_proxy_auth_required(
                    client_stream,
                    self.authentication_manager.realm(),
                )
                .await?;
                return Err(Error::AuthenticationRequired);
            }
        }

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

    async fn shutdown_with_proxy_auth_required<ClientStream>(
        mut stream: ClientStream,
        realm: &str,
    ) -> Result<(), Error>
    where
        ClientStream: Unpin + AsyncRead + AsyncWrite,
    {
        let realm = sanitize_realm(realm);
        let response = format!(
            "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic \
             realm=\"{realm}\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _unused = stream.write(response.as_bytes()).await.context(error::WriteStreamSnafu)?;
        stream.shutdown().await.context(error::ShutdownSnafu)?;
        Ok(())
    }
}

fn sanitize_realm(realm: &str) -> String {
    let sanitized: String =
        realm.chars().filter(|c| *c != '"' && *c != '\\' && !c.is_control()).take(128).collect();
    if sanitized.is_empty() { "Tunelo".to_owned() } else { sanitized }
}
