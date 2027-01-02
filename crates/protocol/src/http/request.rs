use std::str::FromStr;

use bytes::{Bytes, BytesMut};
use http::{HeaderMap, HeaderValue, Method, header::HeaderName};
use snafu::ResultExt;
use tunelo_base::HostAddress;
use url::Url;

use crate::http::{Error, Result, error};

/// A parsed HTTP proxy request header block.
#[derive(Clone, Debug)]
pub struct ParsedRequest {
    pub method: Method,
    pub headers: HeaderMap,
    pub url: Url,
    pub header_buf: Bytes,
}

impl ParsedRequest {
    /// Derives the target host address for proxying.
    #[must_use]
    pub fn host_address(&self) -> Option<HostAddress> {
        if let (&Method::CONNECT, Some(host)) = (&self.method, self.headers.get(http::header::HOST))
        {
            HostAddress::from_str(host.to_str().unwrap_or_default()).ok()
        } else {
            let domain = self.url.host_str()?;
            let port = self.url.port_or_known_default()?;
            Some(HostAddress::new(domain, port))
        }
    }
}

/// Parses one HTTP proxy request from `buf`.
///
/// Returns `Ok(None)` when more bytes are needed.
///
/// # Errors
///
/// Returns an error when the request is malformed.
pub fn parse_request(buf: &mut BytesMut) -> Result<Option<ParsedRequest>> {
    if buf.is_empty() {
        return Ok(None);
    }

    let mut empty_headers = [httparse::EMPTY_HEADER; 32];
    let mut request = httparse::Request::new(&mut empty_headers);
    let status = request.parse(buf.as_ref()).context(error::ParseRequestSnafu)?;

    match status {
        httparse::Status::Partial => Ok(None),
        httparse::Status::Complete(parsed_len) => {
            let method = {
                let method = request.method.ok_or(Error::NoMethodProvided)?;
                Method::from_bytes(method.as_bytes())
                    .map_err(|_| Error::InvalidMethod { method: method.to_owned() })?
            };

            let url = match request.path {
                Some(p) => {
                    if method == Method::CONNECT {
                        // CONNECT uses authority-form (`host:port`), not an
                        // absolute URI.
                        Url::from_str(&format!("http://{p}")).context(error::ParseUrlSnafu)?
                    } else {
                        Url::from_str(p).context(error::ParseUrlSnafu)?
                    }
                }
                None => return Err(Error::NoPathProvided),
            };

            let mut headers = HeaderMap::with_capacity(request.headers.len());
            for header in request.headers {
                let name = HeaderName::from_str(header.name)
                    .map_err(|_| Error::InvalidHeaderName { name: header.name.to_string() })?;
                let value = HeaderValue::from_bytes(header.value).map_err(|_| {
                    Error::InvalidHeaderValue {
                        value: String::from_utf8_lossy(header.value).to_string(),
                    }
                })?;
                let _unused = headers.append(name, value);
            }

            let header_buf = buf.split_to(parsed_len).freeze();
            Ok(Some(ParsedRequest { method, headers, url, header_buf }))
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::{Method, parse_request};

    #[test]
    fn parses_connect_request_target() {
        let mut buf = BytesMut::from(
            "CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n".as_bytes(),
        );
        let req = parse_request(&mut buf).unwrap().unwrap();
        assert_eq!(req.method, Method::CONNECT);
        let host = req.host_address().unwrap();
        assert_eq!(host.to_string(), "example.com:443");
    }

    #[test]
    fn parses_connect_request_target_with_ipv4() {
        let mut buf = BytesMut::from(
            "CONNECT 127.0.0.1:8080 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n".as_bytes(),
        );
        let req = parse_request(&mut buf).unwrap().unwrap();
        assert_eq!(req.method, Method::CONNECT);
        let host = req.host_address().unwrap();
        assert_eq!(host.to_string(), "127.0.0.1:8080");
    }
}
