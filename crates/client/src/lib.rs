mod api;
mod connector;
// FIXME: uncomment this
// mod datagram;
pub mod error;
mod handshake;
mod listener;
mod stream;

pub use self::{
    api::{ClientBuilder, ProxyClient, ProxyRoute, ProxyTcpStream},
    connector::ProxyConnector,
    // FIXME: uncomment this
    // datagram::{ProxyDatagram, Socks5Datagram},
    error::Error,
    handshake::ClientHandshake,
    listener::{ProxyListener, Socks5Listener},
    stream::ProxyStream,
};
