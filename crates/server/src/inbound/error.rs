use std::net::SocketAddr;

use snafu::Snafu;

use crate::inbound::{http, socks};

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub enum Error {
    #[snafu(display("Client {peer_addr} denied by client ACL"))]
    ClientDenied { peer_addr: SocketAddr },

    #[snafu(display("Failed to read initial protocol byte from {peer_addr}: {source}"))]
    DetectProtocol { peer_addr: SocketAddr, source: std::io::Error },

    #[snafu(display("Connection closed before protocol detection from {peer_addr}"))]
    EmptyConnection { peer_addr: SocketAddr },

    #[snafu(display("Unsupported protocol byte 0x{byte:02x} from {peer_addr}"))]
    UnsupportedProtocol { peer_addr: SocketAddr, byte: u8 },

    #[snafu(display(
        "Protocol `{protocol}` is not enabled on listener `{listener}` for peer {peer_addr}"
    ))]
    ProtocolNotEnabled { listener: String, peer_addr: SocketAddr, protocol: &'static str },

    #[snafu(transparent)]
    Socks { source: socks::Error },

    #[snafu(transparent)]
    Http { source: http::Error },
}
