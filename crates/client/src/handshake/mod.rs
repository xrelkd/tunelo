pub mod error;
mod http;
mod socks_v4;
mod socks_v5;

pub use self::error::HandshakeError;

pub struct Handshake<Stream> {
    stream: Stream,
}

impl<Stream> Handshake<Stream>
where
    Stream: Unpin + Send + Sync + tokio::io::AsyncRead + tokio::io::AsyncWrite,
{
    #[inline]
    pub const fn new(stream: Stream) -> Self { Self { stream } }
}
