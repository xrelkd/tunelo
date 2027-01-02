mod backoff;
mod connection_limiter;
mod error;
mod event;
mod executor;

use tokio::sync::mpsc;

pub use self::error::EngineError;
use self::{event::Event, executor::Executor};
use crate::config::ServerConfig;

/// Builder for the server engine.
#[derive(Clone, Debug)]
pub struct ServerBuilder {
    config: ServerConfig,
}

impl ServerBuilder {
    #[must_use]
    pub const fn new(config: ServerConfig) -> Self { Self { config } }

    /// Builds the server engine.
    ///
    /// This does not spawn background tasks; the returned [`Server`] is driven
    /// by calling [`Server::run`].
    ///
    /// # Errors
    ///
    /// Returns an error if the engine cannot be initialized.
    pub fn build(self) -> Result<Server, EngineError> {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        let handle = ServerHandle { event_tx: event_tx.clone() };
        let executor = Executor::new(&self.config, event_tx, event_rx)?;
        Ok(Server { handle, executor })
    }
}

/// A built server engine: control handle + runnable future.
///
/// The engine is not driven until [`Server::run`] is awaited by the caller.
pub struct Server {
    handle: ServerHandle,
    executor: Executor,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server").field("handle", &self.handle).finish_non_exhaustive()
    }
}

impl Server {
    #[must_use]
    pub const fn handle(&self) -> &ServerHandle { &self.handle }

    /// Runs the server engine until shutdown/completion.
    ///
    /// # Errors
    ///
    /// Returns an error if the engine stops with failure.
    pub async fn run(self) -> Result<(), EngineError> { self.executor.run().await }
}

/// Handle for controlling a running server engine.
///
/// Cloneable; does not expose Tokio runtime or cancellation primitives.
#[derive(Clone, Debug)]
pub struct ServerHandle {
    event_tx: mpsc::UnboundedSender<Event>,
}

impl ServerHandle {
    /// Requests graceful shutdown.
    #[tracing::instrument(name = "ServerHandle::shutdown", skip_all)]
    pub fn shutdown(&self) { drop(self.event_tx.send(Event::ShutdownRequested)); }
}
