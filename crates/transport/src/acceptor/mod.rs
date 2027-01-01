use std::{future::Future, io, net::SocketAddr, pin::Pin};

use tokio::net::{TcpListener, TcpStream};

pub type AcceptFuture<'a, S, A> = Pin<Box<dyn Future<Output = io::Result<(S, A)>> + Send + 'a>>;

/// An inbound connection acceptor.
///
/// Abstracted so the server engine can run over TCP, Unix sockets (future),
/// or in-memory streams in unit tests.
pub trait Acceptor: Send {
    type Stream: Send + Unpin + 'static;
    type Addr: Send + Clone + std::fmt::Debug + std::fmt::Display + 'static;

    /// Accepts one inbound connection.
    fn accept(&mut self) -> AcceptFuture<'_, Self::Stream, Self::Addr>;

    /// Returns the local bound address.
    ///
    /// # Errors
    ///
    /// Returns an error when the local address cannot be queried.
    fn local_addr(&self) -> io::Result<Self::Addr>;
}

/// TCP acceptor.
#[derive(Debug)]
pub struct TcpAcceptor {
    listener: TcpListener,
    local_addr: SocketAddr,
}

impl TcpAcceptor {
    /// Binds a TCP acceptor.
    ///
    /// # Errors
    ///
    /// Returns an error when binding fails.
    pub fn bind(addr: SocketAddr) -> io::Result<Self> {
        let std_listener = std::net::TcpListener::bind(addr)?;
        std_listener.set_nonblocking(true)?;
        let listener = TcpListener::from_std(std_listener)?;
        let local_addr = listener.local_addr()?;
        Ok(Self { listener, local_addr })
    }

    #[must_use]
    pub const fn local_addr_socket(&self) -> SocketAddr { self.local_addr }
}

impl Acceptor for TcpAcceptor {
    type Addr = SocketAddr;
    type Stream = TcpStream;

    fn accept(&mut self) -> AcceptFuture<'_, Self::Stream, Self::Addr> {
        Box::pin(async move { self.listener.accept().await })
    }

    fn local_addr(&self) -> io::Result<Self::Addr> { Ok(self.local_addr) }
}

/// In-memory acceptor for tests.
pub struct ChannelAcceptor<S, A> {
    receiver: tokio::sync::mpsc::UnboundedReceiver<(S, A)>,
    local_addr: A,
}

impl<S, A> ChannelAcceptor<S, A> {
    #[must_use]
    pub const fn new(
        receiver: tokio::sync::mpsc::UnboundedReceiver<(S, A)>,
        local_addr: A,
    ) -> Self {
        Self { receiver, local_addr }
    }
}

impl<S, A> Acceptor for ChannelAcceptor<S, A>
where
    S: Send + Unpin + 'static,
    A: Send + Clone + std::fmt::Debug + std::fmt::Display + 'static,
{
    type Addr = A;
    type Stream = S;

    fn accept(&mut self) -> AcceptFuture<'_, Self::Stream, Self::Addr> {
        Box::pin(async move {
            self.receiver
                .recv()
                .await
                .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "channel acceptor closed"))
        })
    }

    fn local_addr(&self) -> io::Result<Self::Addr> { Ok(self.local_addr.clone()) }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::{Acceptor, ChannelAcceptor};

    #[tokio::test]
    async fn channel_acceptor_yields_streams() {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let mut acceptor = ChannelAcceptor::new(rx, "test-listener".to_owned());

        let (mut client, server) = duplex(64);
        tx.send((server, "peer-1".to_owned())).unwrap();
        drop(tx);

        let (mut accepted, addr) = acceptor.accept().await.unwrap();
        assert_eq!(addr, "peer-1");

        client.write_all(b"hi").await.unwrap();
        let mut buf = [0_u8; 2];
        let n = accepted.read_exact(&mut buf).await.unwrap();
        assert_eq!(n, 2);
        assert_eq!(&buf, b"hi");
    }
}
