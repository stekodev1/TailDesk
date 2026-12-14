//! TailDesk user/winlogon session agent (`td-agent`): screen capture, GPU encoding,
//! input injection, audio, and clipboard inside the active desktop session (Tasks 7.3–7.6).

use anyhow::Result;
use clap::Parser;
use td_common::{brand, AppPaths};
use tracing::info;

#[derive(Parser)]
#[command(name = "td-agent", version, about = "TailDesk desktop session agent")]
struct Cli {
    /// Desktop name (`default` or `winlogon`).
    #[arg(long, default_value = "default")]
    desktop: String,
    /// Print capabilities and exit.
    #[arg(long, default_value_t = false)]
    probe: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let paths = AppPaths::resolve().unwrap_or_else(|_| AppPaths::from_root("."));
    let _guard = td_common::logging::init_logging(&paths.log_dir, "td-agent", "info")?;
    let cli = Cli::parse();

    let encoders = td_codec::detect_available_encoders();
    if cli.probe {
        println!(
            "{} agent v{} | desktop={} | encoders={}",
            brand::APP_NAME,
            brand::APP_VERSION,
            cli.desktop,
            encoders.len()
        );
        return Ok(());
    }

    info!(desktop = %cli.desktop, encoders = encoders.len(), "TailDesk agent running");
    tokio::signal::ctrl_c().await?;
    Ok(())
}
