use std::{
    net::SocketAddr,
    path::{Component, PathBuf},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::JoinHandle,
};

pub struct RunningTestService {
    pub addr: SocketAddr,
    shutdown_tx: Option<oneshot::Sender<()>>,
    join: JoinHandle<()>,
}

impl RunningTestService {
    /// Spawns a TCP echo service.
    ///
    /// Behavior:
    /// - echoes arbitrary bytes back
    /// - if a received payload is exactly `ping`/`PING` (line), responds with
    ///   `pong\n`
    /// - keeps connections open until peer closes
    ///
    /// # Panics
    ///
    /// Panics if binding fails.
    pub async fn spawn_tcp_echo() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind tcp echo service");
        let addr = listener.local_addr().expect("local addr");
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        let join = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accepted = listener.accept() => {
                        let Ok((mut stream, _peer)) = accepted else { break; };
                        drop(tokio::spawn(async move {
                            let mut buf = [0_u8; 8192];
                            loop {
                                let n = match stream.read(&mut buf).await {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => n,
                                };
                                let payload = &buf[..n];
                                let response: Vec<u8> = match payload {
                                    b"ping\n" | b"ping\r\n" | b"PING\n" | b"PING\r\n" => b"pong\n".to_vec(),
                                    _ => payload.to_vec(),
                                };
                                if stream.write_all(&response).await.is_err() {
                                    break;
                                }
                            }
                        }));
                    }
                }
            }
        });
        Self { addr, shutdown_tx: Some(shutdown_tx), join }
    }

    /// Spawns a minimal HTTP service for integration tests.
    ///
    /// Supported routes:
    /// - `GET /ping` -> `200 OK` body `pong`
    /// - `GET /health` -> `200 OK` body `ok`
    /// - `GET /echo/<text>` -> `200 OK` body `<text>`
    /// - static files from `static_root` when provided (`GET`/`HEAD`)
    ///
    /// # Panics
    ///
    /// Panics if binding fails.
    pub async fn spawn_http(static_root: Option<PathBuf>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind http service");
        let addr = listener.local_addr().expect("local addr");
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        let join = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accepted = listener.accept() => {
                        let Ok((stream, _peer)) = accepted else { break; };
                        let root = static_root.clone();
                        drop(tokio::spawn(async move {
                            drop(handle_http_connection(stream, root.as_deref()).await);
                        }));
                    }
                }
            }
        });
        Self { addr, shutdown_tx: Some(shutdown_tx), join }
    }

    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        drop(self.join.await);
    }
}

async fn handle_http_connection(
    mut stream: TcpStream,
    static_root: Option<&std::path::Path>,
) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0_u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(end) = find_header_end(&buf) {
            break end;
        }
        if buf.len() > 64 * 1024 {
            write_response(&mut stream, 400, "text/plain", b"bad request", "GET").await?;
            return Ok(());
        }
    };

    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    let status = req
        .parse(&buf[..header_end])
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    if !status.is_complete() {
        write_response(&mut stream, 400, "text/plain", b"bad request", "GET").await?;
        return Ok(());
    }

    let method = req.method.unwrap_or("GET");
    let path = req.path.unwrap_or("/");
    let (raw_route, _query) = path.split_once('?').unwrap_or((path, ""));
    let route = normalize_route(raw_route);

    match (method, route) {
        ("GET" | "HEAD", "/ping") => {
            write_response(&mut stream, 200, "text/plain; charset=utf-8", b"pong", method).await?;
        }
        ("GET" | "HEAD", "/health") => {
            write_response(&mut stream, 200, "text/plain; charset=utf-8", b"ok", method).await?;
        }
        ("GET" | "HEAD", p) if p.starts_with("/echo/") => {
            let body = p.trim_start_matches("/echo/").as_bytes();
            write_response(&mut stream, 200, "text/plain; charset=utf-8", body, method).await?;
        }
        ("GET" | "HEAD", _) => {
            if let Some(root) = static_root
                && let Some(file_path) = resolve_static_path(root, route)
            {
                if let Ok(body) = tokio::fs::read(&file_path).await {
                    let ct = content_type_for(&file_path);
                    write_response(&mut stream, 200, ct, &body, method).await?;
                } else {
                    write_response(
                        &mut stream,
                        404,
                        "text/plain; charset=utf-8",
                        b"not found",
                        method,
                    )
                    .await?;
                }
            } else {
                write_response(&mut stream, 404, "text/plain; charset=utf-8", b"not found", method)
                    .await?;
            }
        }
        _ => {
            write_response(
                &mut stream,
                405,
                "text/plain; charset=utf-8",
                b"method not allowed",
                method,
            )
            .await?;
        }
    }

    Ok(())
}

async fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    method: &str,
) -> std::io::Result<()> {
    let reason = match status {
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "OK",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: \
         {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if method != "HEAD" {
        stream.write_all(body).await?;
    }
    stream.shutdown().await?;
    Ok(())
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

fn resolve_static_path(root: &std::path::Path, request_path: &str) -> Option<PathBuf> {
    let rel = request_path.trim_start_matches('/');
    let rel_path = std::path::Path::new(rel);
    let mut clean = PathBuf::new();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(x) => clean.push(x),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    Some(root.join(clean))
}

fn normalize_route(path: &str) -> &str {
    if let Some(rest) = path.strip_prefix("http://").or_else(|| path.strip_prefix("https://")) {
        // Absolute-form request URI (common when sent to an HTTP proxy).
        return rest.find('/').map_or("/", |idx| &rest[idx..]);
    }
    path
}

fn content_type_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("m3u8") => "application/vnd.apple.mpegurl",
        Some("ts") => "video/mp2t",
        Some("mp4") => "video/mp4",
        Some("txt") => "text/plain; charset=utf-8",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}
