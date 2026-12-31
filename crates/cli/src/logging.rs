use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Initializes process-wide tracing.
///
/// `RUST_LOG` takes precedence; otherwise `default_filter` is used.
pub fn init(default_filter: &str) {
    let filter_layer = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_filter));

    let fmt_layer =
        tracing_subscriber::fmt::layer().pretty().with_thread_ids(true).with_thread_names(true);

    tracing_subscriber::registry().with(filter_layer).with(fmt_layer).init();
}
