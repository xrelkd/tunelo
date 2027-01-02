use std::{
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};

use snafu::ResultExt;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_rustls::{TlsConnector, rustls};
use tunelo_base::{HostAddress, ProxyEndpoint};
use tunelo_client::{ProxyClient, Route};
use url::Url;

use crate::{
    error::{self, ProbeError},
    report::{ProbeDetail, ProbeReport, ProbeStatus},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HttpMethod {
    Get,
    Head,
    Delete,
}

impl HttpMethod {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Delete => "DELETE",
        }
    }
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
}

/// A probe specification describing what to check against a proxy target.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ProbeSpec {
    /// Connect to the proxy endpoint over TCP.
    TcpConnect,
    /// Establish a proxied TCP connection to `destination`.
    TcpThroughProxy { destination: HostAddress },
    /// Send an HTTP request through the proxy and validate the response status.
    HttpThroughProxy { method: HttpMethod, url: Url, expected_status: u16 },
}

impl ProbeSpec {
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::TcpConnect => "tcp-connect",
            Self::TcpThroughProxy { .. } => "tcp-through-proxy",
            Self::HttpThroughProxy { .. } => "http-through-proxy",
        }
    }

    pub(crate) async fn run(
        &self,
        target: &ProxyEndpoint,
        timeout: Option<Duration>,
    ) -> ProbeReport {
        let started = Instant::now();
        let result = match timeout {
            Some(timeout) => tokio::time::timeout(timeout, self.run_once(target))
                .await
                .unwrap_or(Err(ProbeError::Timeout)),
            None => self.run_once(target).await,
        };
        let latency = started.elapsed();
        match result {
            Ok(detail) => ProbeReport {
                probe: self.clone(),
                status: ProbeStatus::Passed,
                latency,
                detail,
                error: None,
            },
            Err(ProbeError::Timeout) => ProbeReport {
                probe: self.clone(),
                status: ProbeStatus::TimedOut,
                latency,
                detail: None,
                error: Some(ProbeError::Timeout),
            },
            Err(err) => ProbeReport {
                probe: self.clone(),
                status: ProbeStatus::Failed,
                latency,
                detail: None,
                error: Some(err),
            },
        }
    }

    async fn run_once(&self, target: &ProxyEndpoint) -> Result<Option<ProbeDetail>, ProbeError> {
        match self {
            Self::TcpConnect => {
                ProxyClient::new(Route::single(target.clone()))
                    .probe_liveness()
                    .await
                    .context(error::ProxyConnectSnafu)?;
                Ok(None)
            }
            Self::TcpThroughProxy { destination } => {
                let stream = ProxyClient::new(Route::single(target.clone()))
                    .connect(destination)
                    .await
                    .context(error::ProxyConnectSnafu)?;
                stream.into_inner().shutdown().await.context(error::ShutdownSnafu)?;
                Ok(Some(ProbeDetail::TcpThroughProxy { destination: destination.clone() }))
            }
            Self::HttpThroughProxy { method, url, expected_status } => {
                let detail = run_http_probe(target, *method, url, *expected_status).await?;
                Ok(Some(detail))
            }
        }
    }
}

async fn run_http_probe(
    target: &ProxyEndpoint,
    method: HttpMethod,
    url: &Url,
    expected_status: u16,
) -> Result<ProbeDetail, ProbeError> {
    let destination = destination_address(url)?;
    let stream = ProxyClient::new(Route::single(target.clone()))
        .connect(&destination)
        .await
        .context(error::ProxyConnectSnafu)?;
    let stream = stream.into_inner();

    let status_code = match url.scheme() {
        "http" => http_round_trip(stream, method, url).await?,
        "https" => {
            let dns_name = host(url)?;
            let server_name = rustls_pki_types::ServerName::try_from(dns_name.as_str())
                .map_err(|source| ProbeError::InvalidDnsName {
                    dns_name: dns_name.clone(),
                    source,
                })?
                .to_owned();
            let mut root_store = rustls::RootCertStore::empty();
            root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let config = rustls::ClientConfig::builder()
                .with_root_certificates(root_store)
                .with_no_client_auth();
            let connector = TlsConnector::from(Arc::new(config));
            let stream = connector.connect(server_name, stream).await.context(error::TlsSnafu)?;
            http_round_trip(stream, method, url).await?
        }
        scheme => return Err(ProbeError::UnsupportedScheme { scheme: scheme.to_owned() }),
    };

    if status_code != expected_status {
        return Err(ProbeError::UnexpectedHttpStatus {
            expected: expected_status,
            actual: status_code,
        });
    }

    Ok(ProbeDetail::Http { method, url: url.clone(), status_code })
}

async fn http_round_trip<S>(mut stream: S, method: HttpMethod, url: &Url) -> Result<u16, ProbeError>
where
    S: Unpin + AsyncRead + AsyncWrite,
{
    let request = build_request(method, url)?;
    let _unused = stream.write(&request).await.context(error::WriteHttpRequestSnafu)?;
    let mut buf = vec![0u8; 1024];
    let _unused = stream.read(&mut buf[..]).await.context(error::ReadHttpResponseSnafu)?;
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut response = httparse::Response::new(&mut headers);
    let res = response.parse(&buf).context(error::ParseHttpResponseSnafu)?;
    if !res.is_complete() {
        return Err(ProbeError::IncompleteHttpResponse);
    }
    drop(stream.shutdown().await);
    response.code.ok_or(ProbeError::MissingHttpStatusCode)
}

fn build_request(method: HttpMethod, url: &Url) -> Result<Vec<u8>, ProbeError> {
    let host = host(url)?;
    let path = url.path();
    let path = if path.is_empty() { "/" } else { path };
    Ok(format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").into_bytes())
}

fn host(url: &Url) -> Result<String, ProbeError> {
    url.host_str().map(ToOwned::to_owned).ok_or(ProbeError::MissingHost)
}

fn destination_address(url: &Url) -> Result<HostAddress, ProbeError> {
    let host = host(url)?;
    let port = url.port_or_known_default().ok_or(ProbeError::MissingPort)?;
    Ok(HostAddress::new(&host, port))
}
