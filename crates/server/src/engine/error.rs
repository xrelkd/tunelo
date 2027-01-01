use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum EngineError {
    #[snafu(display("Could not initialize resolver: {source}"))]
    Resolver { source: tunelo_transport::Error },

    #[snafu(display("Could not create transport: {source}"))]
    Transport { source: tunelo_transport::Error },

    #[snafu(display("Could not bind listener {addr}: {source}"))]
    Bind { addr: std::net::SocketAddr, source: std::io::Error },

    #[snafu(display("Listener task failed: {message}"))]
    ListenerTask { message: String },

    #[snafu(display(
        "Drain timeout ({timeout_ms} ms) exceeded with {active_connections} active connection(s)"
    ))]
    DrainTimeout { timeout_ms: u64, active_connections: usize },

    #[snafu(display("Invalid upstream route: {source}"))]
    InvalidUpstreamRoute { source: tunelo_base::RouteError },

    #[snafu(display("Server engine already stopped"))]
    Stopped,
}
