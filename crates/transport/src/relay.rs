use std::{future::Future, pin::Pin};

use tokio::io::{self, AsyncRead, AsyncWrite};
use tokio_util::sync::CancellationToken;

/// Result of a bidirectional relay.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RelayReport {
    pub client_to_upstream: u64,
    pub upstream_to_client: u64,
}

/// Context for a relay operation.
#[derive(Clone, Debug)]
pub struct RelayContext {
    cancel: CancellationToken,
}

impl RelayContext {
    #[must_use]
    pub const fn new(cancel: CancellationToken) -> Self { Self { cancel } }

    #[must_use]
    pub fn without_cancel() -> Self { Self { cancel: CancellationToken::new() } }

    #[must_use]
    pub fn cancellation_token(&self) -> CancellationToken { self.cancel.clone() }
}

/// Object-safe bidirectional pipe abstraction.
pub trait RelayPipe: Send + Sync {
    fn relay(
        &self,
        client: Pin<Box<dyn DuplexStream>>,
        upstream: Pin<Box<dyn DuplexStream>>,
        ctx: RelayContext,
    ) -> Pin<Box<dyn Future<Output = io::Result<RelayReport>> + Send>>;
}

/// Marker trait for boxed bidirectional streams.
pub trait DuplexStream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T> DuplexStream for T where T: AsyncRead + AsyncWrite + Send + Unpin {}

/// Default copy pipe using `tokio::io::copy_bidirectional`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CopyBidirectionalPipe;

impl RelayPipe for CopyBidirectionalPipe {
    fn relay(
        &self,
        mut client: Pin<Box<dyn DuplexStream>>,
        mut upstream: Pin<Box<dyn DuplexStream>>,
        ctx: RelayContext,
    ) -> Pin<Box<dyn Future<Output = io::Result<RelayReport>> + Send>> {
        Box::pin(async move {
            let token = ctx.cancellation_token();
            tokio::select! {
                () = token.cancelled() => {
                    Ok(RelayReport::default())
                }
                res = io::copy_bidirectional(&mut *client, &mut *upstream) => {
                    let (a, b) = res?;
                    Ok(RelayReport { client_to_upstream: a, upstream_to_client: b })
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{self, AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[tokio::test]
    async fn copy_pipe_relays_data() {
        let (mut c1, s1) = io::duplex(64);
        let (mut c2, s2) = io::duplex(64);

        let pipe = CopyBidirectionalPipe;
        let task = tokio::spawn(async move {
            pipe.relay(Box::pin(s1), Box::pin(s2), RelayContext::without_cancel()).await
        });

        c1.write_all(b"ping").await.unwrap();
        let mut buf = [0_u8; 4];
        let n = c2.read_exact(&mut buf).await.unwrap();
        assert_eq!(n, 4);
        assert_eq!(&buf, b"ping");

        c2.write_all(b"pong").await.unwrap();
        let mut buf2 = [0_u8; 4];
        let n = c1.read_exact(&mut buf2).await.unwrap();
        assert_eq!(n, 4);
        assert_eq!(&buf2, b"pong");

        drop(c1);
        drop(c2);
        let res = task.await.unwrap();
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn copy_pipe_cancel_returns_ok() {
        let (_c1, s1) = io::duplex(64);
        let (_c2, s2) = io::duplex(64);
        let token = CancellationToken::new();
        let pipe = CopyBidirectionalPipe;
        let ctx = RelayContext::new(token.clone());
        let task = tokio::spawn(async move { pipe.relay(Box::pin(s1), Box::pin(s2), ctx).await });
        token.cancel();
        let res = task.await.unwrap();
        assert!(res.is_ok());
    }
}
