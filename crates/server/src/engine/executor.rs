use std::{net::SocketAddr, sync::Arc, time::Duration};

use tokio::{
    net::TcpStream,
    sync::{Mutex, mpsc},
    task::JoinSet,
};
use tokio_util::sync::CancellationToken;
use tunelo_base::Route;
use tunelo_filter::{HostFilter, SimpleFilter};
use tunelo_transport::{
    HickoryResolver, Transport,
    acceptor::{Acceptor, TcpAcceptor},
};

use crate::{
    authentication::AuthenticationManager,
    config as domain,
    engine::{
        backoff::Backoff,
        connection_limiter::{ConnectionLimitKind, ConnectionLimiter},
        error::EngineError,
        event::{Event, ListenerId},
    },
    inbound,
};

pub struct Executor {
    event_tx: mpsc::UnboundedSender<Event>,
    event_rx: mpsc::UnboundedReceiver<Event>,
    shutdown_token: CancellationToken,
    tasks: JoinSet<()>,
    handlers: Vec<Arc<inbound::Handler<TcpStream>>>,
    active_connections: usize,
    active_listeners: usize,
    shutting_down: bool,
    drain_deadline: Option<tokio::time::Instant>,
    drain_timeout: Duration,
    connection_limiter: Arc<ConnectionLimiter>,
    last_error: Option<EngineError>,
}

impl Executor {
    pub fn new(
        config: &domain::ServerConfig,
        event_tx: mpsc::UnboundedSender<Event>,
        event_rx: mpsc::UnboundedReceiver<Event>,
    ) -> Result<Self, EngineError> {
        let shutdown_token = CancellationToken::new();
        let mut tasks = JoinSet::new();
        let handlers = spawn_listeners(config, &event_tx, &shutdown_token, &mut tasks)?;
        spawn_maintenance_tick(event_tx.clone(), shutdown_token.clone(), &mut tasks);

        let active_listeners = handlers.len();
        let connection_limiter =
            Arc::new(ConnectionLimiter::new(&config.limits, config.listeners.len()));

        Ok(Self {
            event_tx,
            event_rx,
            shutdown_token,
            tasks,
            handlers,
            active_connections: 0,
            active_listeners,
            shutting_down: false,
            drain_deadline: None,
            drain_timeout: config.shutdown.drain_timeout,
            connection_limiter,
            last_error: None,
        })
    }

    #[tracing::instrument(name = "ServerExecutor::run", skip_all)]
    pub async fn run(mut self) -> Result<(), EngineError> {
        tracing::info!(listeners = self.active_listeners, "Server engine started");

        loop {
            self.reap_finished_tasks();
            if self.should_stop() {
                break;
            }

            let event = if let Some(deadline) = self.drain_deadline {
                if let Ok(ev) = tokio::time::timeout_at(deadline, self.event_rx.recv()).await {
                    ev
                } else {
                    tracing::warn!(
                        active_connections = self.active_connections,
                        active_listeners = self.active_listeners,
                        drain_timeout = ?self.drain_timeout,
                        "Drain timeout exceeded, forcing shutdown"
                    );
                    let timeout_ms =
                        u64::try_from(self.drain_timeout.as_millis()).unwrap_or(u64::MAX);
                    let _ = self.last_error.get_or_insert(EngineError::DrainTimeout {
                        timeout_ms,
                        active_connections: self.active_connections,
                    });
                    self.shutdown_token.cancel();
                    self.tasks.abort_all();
                    break;
                }
            } else {
                self.event_rx.recv().await
            };

            let Some(event) = event else {
                break;
            };

            self.handle_event(event);
        }

        tracing::info!("Server engine stopped");
        let result = self.last_error.take().map_or(Ok(()), Err);

        // Drain remaining managed tasks after the event loop exits.
        self.shutdown_token.cancel();
        while let Some(res) = self.tasks.join_next().await {
            if let Err(err) = res {
                if err.is_cancelled() {
                    continue;
                }
                tracing::warn!("managed task join error during drain: {err}");
            }
        }
        result
    }

    fn reap_finished_tasks(&mut self) {
        while let Some(joined) = self.tasks.try_join_next() {
            if let Err(err) = joined
                && err.is_panic()
            {
                tracing::error!("managed task panicked: {err}");
                let _ = self.last_error.get_or_insert_with(|| EngineError::ListenerTask {
                    message: format!("task panicked: {err}"),
                });
                self.request_shutdown();
            }
        }
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::ShutdownRequested => {
                self.request_shutdown();
            }
            Event::ListenerStarted { listener, local_addr } => {
                tracing::info!(?listener, %local_addr, "listener started");
            }
            Event::ListenerStopped { listener } => {
                tracing::info!(?listener, "listener stopped");
                self.active_listeners = self.active_listeners.saturating_sub(1);
            }
            Event::ListenerAcceptFailed { listener, error } => {
                tracing::warn!(?listener, "accept failed: {error}");
            }
            Event::ConnectionAccepted { listener, stream, peer } => {
                self.spawn_connection(listener, stream, peer);
            }
            Event::ConnectionFinished { listener, peer, error } => {
                self.active_connections = self.active_connections.saturating_sub(1);
                if let Some(err) = error {
                    tracing::debug!(?listener, %peer, "connection finished with error: {err}");
                }
            }
            Event::MaintenanceTick => {
                // Reap is performed around event handling.
            }
        }
    }

    const fn should_stop(&self) -> bool {
        self.shutting_down && self.active_connections == 0 && self.active_listeners == 0
    }

    fn request_shutdown(&mut self) {
        if !self.shutting_down {
            tracing::info!(drain_timeout = ?self.drain_timeout, "Server engine shutdown requested");
            self.shutting_down = true;
            self.drain_deadline = Some(tokio::time::Instant::now() + self.drain_timeout);
            self.shutdown_token.cancel();
        }
    }

    fn spawn_connection(&mut self, listener: ListenerId, stream: TcpStream, peer: SocketAddr) {
        if self.shutting_down {
            drop(stream);
            return;
        }
        let Some(handler) = self.handlers.get(listener.0).cloned() else {
            tracing::warn!(?listener, %peer, "accepted connection for unknown listener");
            return;
        };

        let permit = match self.connection_limiter.try_acquire(listener) {
            Ok(permit) => permit,
            Err(err) => {
                let kind = match err.kind {
                    ConnectionLimitKind::Global => "global",
                    ConnectionLimitKind::Listener => "per-listener",
                };
                tracing::warn!(
                    ?listener,
                    %peer,
                    active_connections = self.active_connections,
                    max_connections = err.max_connections,
                    limit_kind = kind,
                    "connection limit reached, dropping connection"
                );
                drop(stream);
                return;
            }
        };

        self.active_connections += 1;
        let tx = self.event_tx.clone();
        let _abort = self.tasks.spawn(async move {
            let _permit = permit;
            let error = handler.handle(stream, peer).await.err().map(|e| e.to_string());
            drop(tx.send(Event::ConnectionFinished { listener, peer, error }));
        });
    }
}

fn spawn_listeners(
    config: &domain::ServerConfig,
    event_tx: &mpsc::UnboundedSender<Event>,
    shutdown_token: &CancellationToken,
    tasks: &mut JoinSet<()>,
) -> Result<Vec<Arc<inbound::Handler<TcpStream>>>, EngineError> {
    let resolver = build_resolver()?;
    let filter = build_self_connect_filter(&config.listeners);
    let transport = build_transport(config, resolver, filter)?;
    let auth = Arc::new(Mutex::new(AuthenticationManager::new()));
    let mut handlers = Vec::new();

    for (idx, listener) in config.listeners.iter().cloned().enumerate() {
        let id = ListenerId(idx);
        let service = Arc::new(
            inbound::HandlerBuilder {
                listener_name: listener.name.clone(),
                protocols: listener.protocols.clone(),
                transport: transport.clone(),
                authentication_manager: auth.clone(),
                client_acl: config.acl.client.clone(),
                destination_acl: config.acl.destination.clone(),
            }
            .build(),
        );
        let acceptor = TcpAcceptor::bind(listener.listen)
            .map_err(|source| EngineError::Bind { addr: listener.listen, source })?;
        handlers.push(service);
        spawn_acceptor_task(id, acceptor, event_tx.clone(), shutdown_token.clone(), tasks);
    }

    Ok(handlers)
}

fn build_resolver() -> Result<Arc<HickoryResolver>, EngineError> {
    let resolver = HickoryResolver::from_system_conf()
        .or_else(|e| {
            tracing::warn!("system resolver init failed, fallback default: {e}");
            HickoryResolver::new_default()
        })
        .map_err(|source| EngineError::Resolver { source })?;
    Ok(Arc::new(resolver))
}

fn build_self_connect_filter(listeners: &[domain::ListenerConfig]) -> Arc<dyn HostFilter> {
    let mut self_connect = SimpleFilter::deny_list();
    for l in listeners {
        self_connect.add_socket(l.listen);
    }
    Arc::new(self_connect)
}

fn build_transport(
    config: &domain::ServerConfig,
    resolver: Arc<HickoryResolver>,
    filter: Arc<dyn HostFilter>,
) -> Result<Arc<Transport<TcpStream>>, EngineError> {
    let connect_timeout = Some(config.timeouts.connect);
    let idle_timeout = Some(config.timeouts.idle);
    if let Some(upstream) = &config.upstream {
        let route = Route::try_new(upstream.proxies.clone())
            .map_err(|source| EngineError::InvalidUpstreamRoute { source })?;
        let transport = Transport::proxy(resolver, filter, &route)
            .map_err(|source| EngineError::Transport { source })?
            .with_timeouts(connect_timeout, idle_timeout);
        Ok(Arc::new(transport))
    } else {
        Ok(Arc::new(
            Transport::direct(resolver, filter).with_timeouts(connect_timeout, idle_timeout),
        ))
    }
}

fn spawn_acceptor_task<A>(
    id: ListenerId,
    mut acceptor: A,
    event_tx: mpsc::UnboundedSender<Event>,
    shutdown_token: CancellationToken,
    tasks: &mut JoinSet<()>,
) where
    A: Acceptor<Stream = TcpStream, Addr = SocketAddr> + Send + 'static,
{
    let _abort = tasks.spawn(async move {
        let local_addr =
            acceptor.local_addr().unwrap_or_else(|_| SocketAddr::from(([0, 0, 0, 0], 0)));
        drop(event_tx.send(Event::ListenerStarted { listener: id, local_addr }));

        let mut accept_backoff =
            Backoff::exponential(Duration::from_millis(50), Duration::from_secs(1));

        loop {
            tokio::select! {
                () = shutdown_token.cancelled() => {
                    break;
                }
                accepted = acceptor.accept() => {
                    match accepted {
                        Ok((stream, peer)) => {
                            accept_backoff.reset();
                            if event_tx
                                .send(Event::ConnectionAccepted { listener: id, stream, peer })
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(err) => {
                            if shutdown_token.is_cancelled() {
                                break;
                            }
                            tracing::warn!(listener = ?id, %local_addr, "accept error: {err}");
                            drop(event_tx.send(Event::ListenerAcceptFailed {
                                listener: id,
                                error: err.to_string(),
                            }));

                            let delay = accept_backoff.next_delay();
                            tokio::select! {
                                () = shutdown_token.cancelled() => break,
                                () = tokio::time::sleep(delay) => {}
                            }
                        }
                    }
                }
            }
        }

        drop(event_tx.send(Event::ListenerStopped { listener: id }));
    });
}

fn spawn_maintenance_tick(
    event_tx: mpsc::UnboundedSender<Event>,
    shutdown_token: CancellationToken,
    tasks: &mut JoinSet<()>,
) {
    let _abort = tasks.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                () = shutdown_token.cancelled() => {
                    break;
                }
                _ = tick.tick() => {
                    if event_tx.send(Event::MaintenanceTick).is_err() {
                        break;
                    }
                }
            }
        }
    });
}
