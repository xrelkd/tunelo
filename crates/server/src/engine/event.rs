use std::net::SocketAddr;

use tokio::net::TcpStream;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ListenerId(pub usize);

#[derive(Debug)]
pub enum Event {
    ShutdownRequested,
    ListenerStarted {
        listener: ListenerId,
        local_addr: SocketAddr,
    },
    ListenerStopped {
        listener: ListenerId,
    },
    ListenerAcceptFailed {
        listener: ListenerId,
        error: String,
    },
    ConnectionAccepted {
        listener: ListenerId,
        stream: TcpStream,
        peer: SocketAddr,
    },
    ConnectionFinished {
        listener: ListenerId,
        peer: SocketAddr,
        error: Option<String>,
    },
    /// Periodic maintenance signal (task reap / housekeeping).
    MaintenanceTick,
}
