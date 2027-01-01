use std::net::SocketAddr;

use futures::FutureExt;
use snafu::ResultExt;
use tokio::net::TcpStream;
use tunelo_base::{HostAddress, Route};
use tunelo_client::ProxyClient;

use crate::{
    Error,
    connector::{Connect, Connector},
    error,
};

#[derive(Clone)]
pub struct ProxyConnector {
    client: ProxyClient,
}

impl ProxyConnector {
    #[inline]
    #[must_use]
    pub fn new(route: &Route) -> Self { Self { client: ProxyClient::new(route.clone()) } }
}

impl Connector for ProxyConnector {
    type Error = Error;
    type Stream = TcpStream;

    fn connect(&self, host: &HostAddress) -> Connect<Self::Stream, Self::Error> {
        let host = host.clone();
        let client = self.client.clone();

        async move {
            let stream = client.connect(&host).await.context(error::ConnectProxyServerSnafu)?;
            Ok(stream.into_inner())
        }
        .boxed()
    }

    fn connect_addr(&self, addr: &SocketAddr) -> Connect<Self::Stream, Self::Error> {
        let host = HostAddress::from(*addr);
        self.connect(&host)
    }
}
