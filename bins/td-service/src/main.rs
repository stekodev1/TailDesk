//! TailDesk system service (`td-service`): manages session agents, SendSAS (Ctrl+Alt+Del),
//! and unattended access across user sessions and `winsta0\winlogon` (Tasks 7.1, 7.3, 7.4).

use anyhow::Result;
use clap::{Parser, Subcommand};
use td_common::{brand, AppConfig, AppPaths};
use tracing::info;

#[derive(Parser)]
#[command(name = "td-service", version, about = "TailDesk system service")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the service loop in foreground (used by SCM/systemd/launchd or dev mode).
    Run,
    /// Print service configuration and IPC endpoint status.
    Status,
}

#[tokio::main]
async fn main() -> Result<()> {
    let paths = AppPaths::resolve().unwrap_or_else(|_| AppPaths::from_root("."));
    let _guard = td_common::logging::init_logging(&paths.log_dir, "td-service", "info")?;
    let cfg = AppConfig::load_or_default(&paths.config_file()).unwrap_or_default();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Commands::Status) {
        Commands::Status => {
            println!(
                "{} service v{} | port={} | scope={:?} | ipc={}",
                brand::APP_NAME,
                brand::APP_VERSION,
                cfg.network.port,
                cfg.network.listen_scope,
                if cfg!(windows) {
                    td_ipc::WINDOWS_PIPE_NAME
                } else {
                    td_ipc::UNIX_SOCKET_PATH
                }
            );
        }
        Commands::Run => {
            info!(
                port = cfg.network.port,
                scope = ?cfg.network.listen_scope,
                "TailDesk service started"
            );
            tokio::signal::ctrl_c().await?;
            info!("TailDesk service shutting down cleanly");
        }
    }
    Ok(())
}
