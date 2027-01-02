use snafu::ResultExt;
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tunelo_base::{HostAddress, ProxyEndpoint};

use crate::{
    Route,
    error::{self, Result},
    handshake::Handshake,
};

pub async fn connect_tcp(route: &Route, target: &HostAddress) -> Result<TcpStream> {
    let hops = route.hops();
    let first = route.first();
    let mut stream = TcpStream::connect(first.host_address().to_string())
        .await
        .context(error::ConnectProxyServerSnafu)?;

    if hops.len() == 1 {
        handshake(&mut stream, first, target).await?;
        return Ok(stream);
    }

    for window in hops.windows(2) {
        let [current, next] = window else { unreachable!("windows(2) yields pairs") };
        if let Err(err) = handshake(&mut stream, current, &next.host_address()).await {
            drop(stream.shutdown().await);
            return Err(err);
        }
    }

    let last = route.last();
    if let Err(err) = handshake(&mut stream, last, target).await {
        drop(stream.shutdown().await);
        return Err(err);
    }

    Ok(stream)
}

pub async fn probe(route: &Route) -> Result<()> {
    let hops = route.hops();
    let first = route.first();
    let mut stream = TcpStream::connect(first.host_address().to_string())
        .await
        .context(error::ConnectProxyServerSnafu)?;

    if hops.len() > 1 {
        // For a chain, verify we can establish tunnels through intermediate
        // hops.
        for window in hops.windows(2) {
            let [current, next] = window else { unreachable!("windows(2) yields pairs") };
            if let Err(err) = handshake(&mut stream, current, &next.host_address()).await {
                drop(stream.shutdown().await);
                return Err(err);
            }
        }
    }

    stream.shutdown().await.context(error::ShutdownSnafu)?;
    Ok(())
}

async fn handshake<S>(stream: &mut S, proxy: &ProxyEndpoint, target: &HostAddress) -> Result<()>
where
    S: Unpin + Send + Sync + AsyncRead + AsyncWrite,
{
    let mut hs = Handshake::new(stream);
    match proxy {
        ProxyEndpoint::Socks4a { id, .. } => {
            hs.handshake_socks_v4_tcp_connect(target, id.as_deref().map(str::as_bytes)).await?;
        }
        ProxyEndpoint::Socks5 { username, password, .. } => {
            let _bound = hs
                .handshake_socks_v5_tcp_connect(target, username.as_deref(), password.as_deref())
                .await?;
        }
        ProxyEndpoint::HttpTunnel { user_agent, username, password, .. } => {
            hs.handshake_http_tunnel(
                target,
                user_agent.as_deref(),
                username.as_deref(),
                password.as_deref(),
            )
            .await?;
        }
    }
    Ok(())
}
