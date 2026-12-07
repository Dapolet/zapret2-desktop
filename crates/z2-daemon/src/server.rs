use std::collections::HashMap;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, Notify};
use z2_core::flowseal;
use z2_core::ipc::{Request, Response};
use z2_core::profile::{builtin_profiles, validate_runtime_profile, EngineKind, Profile};
use z2_core::strategy_store::StrategyStore;
use z2_core::Result;

use crate::logging::LogBuffer;
use crate::supervisor::Supervisor;

#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
pub struct Server {
    socket: std::path::PathBuf,
    supervisor: Arc<Mutex<Supervisor>>,
    logs: Arc<LogBuffer>,
    shutdown: Arc<Notify>,
}

impl Server {
    pub fn new(
        socket: std::path::PathBuf,
        supervisor: Arc<Mutex<Supervisor>>,
        logs: Arc<LogBuffer>,
        shutdown: Arc<Notify>,
    ) -> Self {
        Self {
            socket,
            supervisor,
            logs,
            shutdown,
        }
    }

    #[cfg(unix)]
    pub async fn run(self) -> Result<()> {
        use std::fs;
        use tokio::net::UnixListener;

        if let Some(parent) = self.socket.parent() {
            fs::create_dir_all(parent)?;
        }
        if self.socket.exists() {
            // A stale socket from a crashed daemon. If another daemon is
            // actually alive, bind() below fails and the caller keeps the old
            // one; removing first is the standard Unix pattern.
            let _ = fs::remove_file(&self.socket);
        }
        let listener = UnixListener::bind(&self.socket)?;
        secure_socket(&self.socket, &self.logs);
        self.logs
            .info("daemon", format!("listening on {}", self.socket.display()));

        loop {
            tokio::select! {
                _ = self.shutdown.notified() => break,
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, _addr)) => {
                            let supervisor = self.supervisor.clone();
                            let logs = self.logs.clone();
                            let shutdown = self.shutdown.clone();
                            tokio::spawn(async move {
                                if let Err(err) = handle_stream(stream, supervisor, logs, shutdown).await {
                                    tracing::warn!("connection closed with error: {err}");
                                }
                            });
                        }
                        Err(err) => {
                            self.logs.warn("daemon", format!("accept failed: {err}"));
                        }
                    }
                }
            }
        }

        let _ = fs::remove_file(&self.socket);
        self.logs.info("daemon", "server stopped");
        Ok(())
    }

    #[cfg(windows)]
    pub async fn run(self) -> Result<()> {
        use tokio::net::windows::named_pipe::ServerOptions;

        let pipe_name = self.socket.to_string_lossy().to_string();
        let mut server = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(&pipe_name)?;
        self.logs
            .info("daemon", format!("listening on {pipe_name}"));

        loop {
            tokio::select! {
                _ = self.shutdown.notified() => break,
                connected = server.connect() => {
                    if let Err(err) = connected {
                        self.logs.warn("daemon", format!("pipe connect failed: {err}"));
                        continue;
                    }
                    // Create the next instance before handing this one to a
                    // task, otherwise a second client would get ERROR_PIPE_BUSY.
                    let next = ServerOptions::new()
                        .reject_remote_clients(true)
                        .create(&pipe_name)?;
                    let stream = server;
                    server = next;
                    let supervisor = self.supervisor.clone();
                    let logs = self.logs.clone();
                    let shutdown = self.shutdown.clone();
                    tokio::spawn(async move {
                        if let Err(err) = handle_stream(stream, supervisor, logs, shutdown).await {
                            tracing::warn!("connection closed with error: {err}");
                        }
                    });
                }
            }
        }

        self.logs.info("daemon", "server stopped");
        Ok(())
    }

    #[cfg(not(any(unix, windows)))]
    pub async fn run(self) -> Result<()> {
        Err(z2_core::Error::unsupported(
            "no IPC transport for this operating system",
        ))
    }
}

async fn handle_stream<S>(
    stream: S,
    supervisor: Arc<Mutex<Supervisor>>,
    logs: Arc<LogBuffer>,
    shutdown: Arc<Notify>,
) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();

    loop {
        line.clear();
        let read = reader.read_line(&mut line).await?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let (response, stop) = match serde_json::from_str::<Request>(trimmed) {
            Ok(request) => handle_request(request, &supervisor, &logs).await,
            Err(err) => (
                Response::Error {
                    code: "bad-request".into(),
                    message: format!("invalid JSON request: {err}"),
                },
                false,
            ),
        };

        let mut encoded = serde_json::to_string(&response)?;
        encoded.push('\n');
        write_half.write_all(encoded.as_bytes()).await?;
        write_half.flush().await?;

        if stop {
            shutdown.notify_one();
            break;
        }
    }
    Ok(())
}

async fn handle_request(
    request: Request,
    supervisor: &Arc<Mutex<Supervisor>>,
    logs: &Arc<LogBuffer>,
) -> (Response, bool) {
    match request {
        Request::Hello { protocol, client } => {
            if protocol != z2_core::PROTOCOL_VERSION {
                return (
                    Response::Error {
                        code: "protocol-mismatch".into(),
                        message: format!(
                            "daemon protocol {} does not match client protocol {} (client {client})",
                            z2_core::PROTOCOL_VERSION,
                            protocol
                        ),
                    },
                    false,
                );
            }
            let guard = supervisor.lock().await;
            (
                Response::Hello {
                    protocol: z2_core::PROTOCOL_VERSION,
                    daemon_version: z2_core::version().to_string(),
                    platform: guard.platform().name().to_string(),
                    elevated: guard.platform().is_elevated(),
                },
                false,
            )
        }
        Request::Status => {
            let mut guard = supervisor.lock().await;
            (Response::Status(guard.status()), false)
        }
        Request::Start { profile, mode } => {
            let guard = supervisor.lock().await;
            let mut roots = vec![
                guard.paths().resources.clone(),
                guard.paths().data.clone(),
                guard.paths().strategies.clone(),
                guard.paths().runtime.clone(),
            ];
            if let Ok(binary) = guard.platform().engine_binary(guard.paths()) {
                if let Some(parent) = binary.parent() {
                    roots.push(parent.to_path_buf());
                }
            }
            drop(guard);

            if let Err(err) = validate_runtime_profile(&profile, &roots) {
                return (
                    Response::Error {
                        code: "invalid-profile".into(),
                        message: err.to_string(),
                    },
                    false,
                );
            }

            let mut guard = supervisor.lock().await;
            match guard.start(*profile, mode).await {
                Ok(()) => (
                    Response::Ok {
                        message: "started".into(),
                    },
                    false,
                ),
                Err(err) => (
                    Response::Error {
                        code: "start-failed".into(),
                        message: err.to_string(),
                    },
                    false,
                ),
            }
        }
        Request::Stop => {
            let mut guard = supervisor.lock().await;
            match guard.stop().await {
                Ok(()) => (
                    Response::Ok {
                        message: "stopped".into(),
                    },
                    false,
                ),
                Err(err) => (
                    Response::Error {
                        code: "stop-failed".into(),
                        message: err.to_string(),
                    },
                    false,
                ),
            }
        }
        Request::Logs { after_seq, limit } => {
            let (entries, next_seq) = logs.since(after_seq, limit);
            (Response::Logs { entries, next_seq }, false)
        }
        Request::ClearLogs => {
            logs.clear();
            (
                Response::Ok {
                    message: "logs cleared".into(),
                },
                false,
            )
        }
        Request::Profiles => {
            let guard = supervisor.lock().await;
            (
                Response::Profiles {
                    profiles: daemon_profiles(&guard),
                },
                false,
            )
        }
        Request::InstalledVersions => {
            let guard = supervisor.lock().await;
            (
                Response::Installed {
                    versions: daemon_installed_versions(&guard),
                },
                false,
            )
        }
        Request::ImportStrategy {
            source_id,
            version,
            filename,
            bytes,
        } => {
            if bytes.len() > 256 * 1024 * 1024 {
                return (
                    Response::Error {
                        code: "too-large".into(),
                        message: "strategy archive is larger than 256 MB".into(),
                    },
                    false,
                );
            }
            let guard = supervisor.lock().await;
            let store = StrategyStore::new(guard.paths().strategies.clone());
            match store.install_archive(&source_id, &version, &filename, &bytes) {
                Ok(bundle) => match flowseal::parse_bundle(&bundle.path, &bundle.version) {
                    Ok(_) => (
                        Response::Profiles {
                            profiles: daemon_profiles(&guard),
                        },
                        false,
                    ),
                    Err(err) => {
                        let _ = store.remove(&source_id, &version);
                        (
                            Response::Error {
                                code: "invalid-bundle".into(),
                                message: err.to_string(),
                            },
                            false,
                        )
                    }
                },
                Err(err) => (
                    Response::Error {
                        code: "import-failed".into(),
                        message: err.to_string(),
                    },
                    false,
                ),
            }
        }
        Request::Probe { target, timeout_ms } => {
            let guard = supervisor.lock().await;
            let result = guard.probe(&target, timeout_ms).await;
            (Response::Probe(result), false)
        }
        Request::Doctor => {
            let mut guard = supervisor.lock().await;
            (Response::Doctor(guard.doctor()), false)
        }
        Request::InstallService => {
            let guard = supervisor.lock().await;
            match guard.install_service().await {
                Ok(()) => (
                    Response::Ok {
                        message: "helper installed".into(),
                    },
                    false,
                ),
                Err(err) => (
                    Response::Error {
                        code: "install-failed".into(),
                        message: err.to_string(),
                    },
                    false,
                ),
            }
        }
        Request::UninstallService => {
            let guard = supervisor.lock().await;
            match guard.uninstall_service().await {
                Ok(()) => (
                    Response::Ok {
                        message: "helper removed".into(),
                    },
                    true,
                ),
                Err(err) => (
                    Response::Error {
                        code: "uninstall-failed".into(),
                        message: err.to_string(),
                    },
                    false,
                ),
            }
        }
        Request::Shutdown => {
            let mut guard = supervisor.lock().await;
            guard.stop().await.ok();
            (
                Response::Ok {
                    message: "shutting down".into(),
                },
                true,
            )
        }
    }
}

fn daemon_profiles(supervisor: &Supervisor) -> Vec<Profile> {
    let mut profiles = builtin_profiles(EngineKind::current(), &supervisor.paths().resources);
    let store = StrategyStore::new(supervisor.paths().strategies.clone());
    for bundle in store.list() {
        let active = store
            .active(&bundle.source_id)
            .map(|active| active.version == bundle.version)
            .unwrap_or(false);
        if !active {
            continue;
        }
        match flowseal::parse_bundle(&bundle.path, &bundle.version) {
            Ok(parsed) => profiles.extend(parsed),
            Err(err) => tracing::warn!("cannot parse {}: {err}", bundle.path.display()),
        }
    }
    profiles.sort_by(|a, b| {
        b.builtin
            .cmp(&a.builtin)
            .then_with(|| a.source.label().cmp(&b.source.label()))
            .then_with(|| a.name.cmp(&b.name))
    });
    profiles
}

fn daemon_installed_versions(supervisor: &Supervisor) -> HashMap<String, String> {
    let mut versions = HashMap::new();
    let store = StrategyStore::new(supervisor.paths().strategies.clone());
    for bundle in store.list() {
        if let Some(active) = store.active(&bundle.source_id) {
            if active.version == bundle.version {
                versions.insert(bundle.source_id.clone(), bundle.version);
            }
        }
    }
    for (id, file) in [
        ("zapret2", "engines/VERSION"),
        ("tg-ws-proxy", "engines/tg-ws-proxy-rs.VERSION"),
    ] {
        if let Ok(version) = std::fs::read_to_string(supervisor.paths().resources.join(file)) {
            let version = version.trim();
            if !version.is_empty() {
                versions.insert(id.to_string(), version.to_string());
            }
        }
    }
    versions
}

#[cfg(unix)]
fn secure_socket(path: &std::path::Path, logs: &LogBuffer) {
    use std::ffi::CString;
    use std::fs;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;

    if let Err(err) = fs::set_permissions(path, fs::Permissions::from_mode(0o600)) {
        logs.warn("daemon", format!("cannot chmod the socket: {err}"));
    }

    if unsafe { libc::geteuid() } != 0 {
        return;
    }
    let Some(uid) = console_uid() else {
        logs.warn(
            "daemon",
            "cannot determine the interactive user; the socket stays root-only",
        );
        return;
    };
    let c_path = match CString::new(path.as_os_str().as_bytes()) {
        Ok(path) => path,
        Err(_) => return,
    };
    let rc = unsafe { libc::chown(c_path.as_ptr(), uid, 0) };
    if rc != 0 {
        logs.warn(
            "daemon",
            format!(
                "cannot hand the socket to uid {uid}: {}",
                std::io::Error::last_os_error()
            ),
        );
    }
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(target_os = "macos")]
fn console_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/dev/console")
        .ok()
        .map(|meta| meta.uid())
        .filter(|uid| *uid != 0)
}

#[cfg(target_os = "linux")]
fn console_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    if let Ok(meta) = std::fs::metadata("/dev/console") {
        if meta.uid() != 0 {
            return Some(meta.uid());
        }
    }
    // systemd-logind creates /run/user/<uid> for the active sessions.
    std::fs::read_dir("/run/user")
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .max()
}
