mod logging;
mod server;
mod supervisor;

use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use tokio::sync::{Mutex, Notify};
use tracing_subscriber::EnvFilter;
use z2_core::config::AppConfig;
use z2_core::Paths;

use crate::logging::LogBuffer;
use crate::server::Server;
use crate::supervisor::Supervisor;

#[derive(Debug, Parser)]
#[command(
    name = "z2-daemon",
    version,
    about = "zapret2-desktop privileged helper"
)]
struct Args {
    /// Override the IPC socket path (useful for development).
    #[arg(long)]
    socket: Option<PathBuf>,

    /// Kept for launchd/systemd compatibility; the daemon always runs in the
    /// foreground and lets the service manager supervise it.
    #[arg(long)]
    foreground: bool,

    /// Install the launchd daemon/systemd unit/scheduled task and exit.
    #[arg(long)]
    install: bool,

    /// Remove the service and exit.
    #[arg(long)]
    uninstall: bool,

    /// Print the socket path and exit.
    #[arg(long)]
    print_socket: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,z2_daemon=debug")),
        )
        .with_target(false)
        .init();

    let args = Args::parse();
    let root = z2_platform::is_root();

    let mut paths = if root {
        Paths::discover_system()?
    } else {
        Paths::discover()?
    };
    if !root {
        // A development daemon must not try to bind /var/run or /run.
        paths.runtime = paths.data.join("runtime");
        std::fs::create_dir_all(&paths.runtime)?;
    }
    let socket = args.socket.clone().unwrap_or_else(|| paths.socket_path());

    if args.print_socket {
        println!("{}", socket.display());
        return Ok(());
    }

    let platform = z2_platform::current();

    if args.install {
        let exe = std::env::current_exe()?;
        platform.install_service(&exe, &paths)?;
        println!("helper installed");
        return Ok(());
    }
    if args.uninstall {
        platform.uninstall_service(&paths)?;
        println!("helper removed");
        return Ok(());
    }

    if !args.foreground {
        tracing::info!("running in the foreground (the service manager supervises this process)");
    }

    let logs = Arc::new(LogBuffer::default());
    logs.info(
        "daemon",
        format!(
            "zapret2-daemon {} starting on {} (elevated: {})",
            z2_core::version(),
            platform.name(),
            platform.is_elevated()
        ),
    );
    if !platform.is_elevated() {
        logs.warn(
            "daemon",
            "not elevated: traffic interception will be refused. Run as root/Administrator for real use.",
        );
    }

    if let Err(err) = platform.repair(&paths) {
        logs.warn("daemon", format!("platform repair failed: {err}"));
    }

    let config = AppConfig::load(&paths.config_file()).unwrap_or_default();
    let supervisor = Arc::new(Mutex::new(Supervisor::new(
        platform,
        paths,
        config,
        logs.clone(),
    )));
    let shutdown = Arc::new(Notify::new());

    spawn_signal_handler(shutdown.clone());
    let server = Server::new(socket, supervisor, logs, shutdown);
    server.run().await?;
    Ok(())
}

fn spawn_signal_handler(shutdown: Arc<Notify>) {
    tokio::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{signal, SignalKind};
            let mut term = match signal(SignalKind::terminate()) {
                Ok(signal) => signal,
                Err(_) => return,
            };
            let mut int = match signal(SignalKind::interrupt()) {
                Ok(signal) => signal,
                Err(_) => return,
            };
            tokio::select! {
                _ = term.recv() => {}
                _ = int.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        shutdown.notify_one();
    });
}
