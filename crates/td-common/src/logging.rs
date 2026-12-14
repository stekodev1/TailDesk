//! Structured logging with daily rotating file output via `tracing`.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{fmt, EnvFilter};

use crate::error::{TdError, TdResult};

/// Initialize tracing subscriber with console + daily rotating file output.
/// Keep the returned `WorkerGuard` alive for the lifetime of the process.
pub fn init_logging(log_dir: &Path, component: &str, default_level: &str) -> TdResult<WorkerGuard> {
    std::fs::create_dir_all(log_dir).map_err(|source| TdError::IoPath {
        path: log_dir.to_path_buf(),
        source,
    })?;

    let file_appender = tracing_appender::rolling::daily(log_dir, format!("{component}.log"));
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt::layer().with_target(true))
        .with(fmt::layer().with_ansi(false).with_writer(non_blocking))
        .try_init();

    Ok(guard)
}
