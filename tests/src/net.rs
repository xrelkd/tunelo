use std::time::Duration;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tunelo_base::HostAddress;
use tunelo_client::ProxyClient;

/// Reserves a local ephemeral port for tests.
///
/// # Panics
///
/// Panics if the port cannot be reserved.
#[must_use]
pub fn reserve_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local addr").port();
    drop(listener);
    port
}

/// Connects through a proxy with small retries to absorb startup races.
///
/// # Panics
///
/// Panics if all attempts fail.
pub async fn connect_with_retry(
    client: &ProxyClient,
    target: &HostAddress,
) -> tunelo_client::ProxiedStream<TcpStream> {
    let mut last_err = None;
    for _ in 0..50 {
        match client.connect(target).await {
            Ok(stream) => return stream,
            Err(err) => {
                last_err = Some(err);
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
    panic!("failed to connect through proxy: {last_err:?}");
}

#[must_use]
pub fn pseudo_random_bytes(len: usize, seed: u64) -> Vec<u8> {
    // Simple xorshift64* for deterministic pseudo-random test data.
    let mut x = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        #[allow(clippy::cast_possible_truncation)]
        out.push((v & 0xFF) as u8);
    }
    out
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status_code: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Sends a minimal HTTP/1.1 GET request over an already-connected stream and
/// reads the full response (Content-Length or until EOF).
///
/// # Panics
///
/// Panics on I/O or parse errors.
pub async fn http_get<S>(stream: &mut S, host: &str, path: &str) -> HttpResponse
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.expect("write http request");

    let mut buf = Vec::new();
    let mut tmp = [0_u8; 4096];
    let mut header_end = None;
    loop {
        let n = stream.read(&mut tmp).await.expect("read http response");
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if header_end.is_none() {
            header_end = find_header_end(&buf);
        }
        if let Some(end) = header_end {
            let content_len = parse_content_length(&buf[..end]);
            if let Some(len) = content_len
                && buf.len() >= end + len
            {
                buf.truncate(end + len);
                break;
            }
        }
    }

    let end = header_end.expect("http response header end");
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut response = httparse::Response::new(&mut headers);
    let status = response.parse(&buf[..end]).expect("parse http response");
    assert!(status.is_complete(), "incomplete http response");
    let status_code = response.code.expect("status code");
    let headers_out = response
        .headers
        .iter()
        .filter(|h| !h.name.is_empty())
        .map(|h| (h.name.to_string(), String::from_utf8_lossy(h.value).into_owned()))
        .collect();
    let body = buf[end..].to_vec();
    HttpResponse { status_code, headers: headers_out, body }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

fn parse_content_length(headers: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(headers).ok()?;
    for line in text.lines() {
        let Some((name, value)) = line.split_once(':') else { continue };
        if name.eq_ignore_ascii_case("content-length") {
            return value.trim().parse().ok();
        }
    }
    None
}
