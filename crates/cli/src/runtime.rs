use snafu::ResultExt;
use tokio::runtime::Runtime;

use crate::error::{self, RuntimeError};

/// Builds the default multi-thread Tokio runtime.
///
/// # Errors
///
/// Returns an error if the runtime cannot be initialized.
pub fn build(thread_name: &str) -> Result<Runtime, RuntimeError> {
    tracing::info!("Initializing Tokio runtime");
    tokio::runtime::Builder::new_multi_thread()
        .thread_name(thread_name)
        .enable_all()
        .build()
        .context(error::InitializeTokioRuntimeSnafu)
}
