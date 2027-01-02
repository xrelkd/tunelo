#[cfg(test)]
mod tests;

use base64::Engine as _;
use bytes::BytesMut;
use snafu::ResultExt;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tunelo_base::HostAddress;

use crate::handshake::{Handshake, HandshakeError, error};

const INITIAL_BUF_SIZE: usize = 128;
const BUF_ADDITIONAL_SIZE: usize = 128;
const MAX_BUF_SIZE: usize = 512;

impl<Stream> Handshake<Stream>
where
    Stream: Unpin + Send + Sync + AsyncRead + AsyncWrite,
{
    /// Establishes an HTTP tunnel to the target host through the CONNECT
    /// method.
    ///
    /// # Errors
    ///
    /// Returns an error if the handshake fails.
    pub async fn handshake_http_tunnel(
        &mut self,
        target_host: &HostAddress,
        user_agent: Option<&str>,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<(), HandshakeError> {
        let request = {
            use std::fmt::Write;
            let host = target_host.to_string();
            let mut req = BytesMut::with_capacity(128);
            write!(req, "CONNECT {host} HTTP/1.1\r\n").context(error::BuildHttpRequestSnafu)?;
            write!(req, "Host: {host}\r\n").context(error::BuildHttpRequestSnafu)?;

            if let Some(ua) = user_agent {
                write!(req, "User-Agent: {ua}\r\n").context(error::BuildHttpRequestSnafu)?;
            }

            if let (Some(username), Some(password)) = (username, password) {
                let auth = basic_auth(username, password);
                write!(req, "Proxy-Authorization: Basic {auth}\r\n")
                    .context(error::BuildHttpRequestSnafu)?;
            }

            write!(req, "\r\n").context(error::BuildHttpRequestSnafu)?;
            req
        };
        let _unused = self.stream.write(request.as_ref()).await.context(error::WriteStreamSnafu)?;

        let mut buf = BytesMut::with_capacity(INITIAL_BUF_SIZE);
        let msg = loop {
            let _n = self.stream.read_buf(&mut buf).await.context(error::ReadStreamSnafu)?;
            match parse_header(&mut buf)? {
                None => {
                    if buf.capacity() < MAX_BUF_SIZE {
                        buf.reserve(std::cmp::min(
                            BUF_ADDITIONAL_SIZE,
                            MAX_BUF_SIZE - buf.capacity(),
                        ));
                        continue;
                    }
                    return Err(HandshakeError::HttpResponseTooLarge);
                }
                Some(msg) => break msg,
            }
        };

        match msg.status_code {
            200 => Ok(()),
            status_code => Err(HandshakeError::HttpConnectRejected { status_code }),
        }
    }
}

#[inline]
fn basic_auth(username: &str, password: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"))
}

struct ParsedMessage {
    status_code: u16,
}

fn parse_header(buf: &mut BytesMut) -> Result<Option<ParsedMessage>, HandshakeError> {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut response = httparse::Response::new(&mut headers);
    match response.parse(&buf[..]) {
        Err(source) => Err(HandshakeError::ParseHttpResponse { source }),
        Ok(httparse::Status::Partial) => Ok(None),
        Ok(httparse::Status::Complete(parsed_len)) => {
            let status_code = response.code.ok_or(HandshakeError::NoHttpResponseCode)?;
            let _header_buf = buf.split_to(parsed_len).freeze();
            Ok(Some(ParsedMessage { status_code }))
        }
    }
}
