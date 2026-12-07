use std::path::{Path, PathBuf};
use std::time::Duration;

use z2_core::ipc::{Request, Response};
use z2_core::Paths;

/// Thin JSON-lines client for the privileged daemon.
///
/// The primary socket is the system one (`/var/run/...` or `/run/...`). A
/// user-level fallback socket is used by `ensure_running` during development
/// and when the helper has not been installed yet.
pub struct DaemonClient {
    primary: PathBuf,
    fallback: PathBuf,
}

impl DaemonClient {
    pub fn new(paths: &Paths) -> Self {
        #[cfg(windows)]
        let fallback = PathBuf::from(r"\\.\pipe\zapret2-desktop-dev");
        #[cfg(not(windows))]
        let fallback = paths.data.join("runtime/daemon.sock");
        Self {
            primary: paths.socket_path(),
            fallback,
        }
    }

    pub fn active_socket(&self) -> PathBuf {
        #[cfg(windows)]
        {
            self.primary.clone()
        }
        #[cfg(not(windows))]
        {
            if self.primary.exists() {
                self.primary.clone()
            } else {
                self.fallback.clone()
            }
        }
    }

    pub async fn request(&self, request: &Request) -> Result<Response, String> {
        let mut last_error = String::from("daemon is not running");
        for socket in [&self.primary, &self.fallback] {
            match self.request_on(socket, request).await {
                Ok(response) => return Ok(response),
                Err(err) => last_error = err,
            }
        }
        Err(last_error)
    }

    pub async fn ping(&self) -> bool {
        matches!(
            self.request(&Request::Hello {
                protocol: z2_core::PROTOCOL_VERSION,
                client: format!("zapret2-desktop/{}", z2_core::version()),
            })
            .await,
            Ok(Response::Hello { .. })
        )
    }

    /// Connect if possible; otherwise launch a user-level daemon so the UI can
    /// still be exercised before the privileged helper is installed.
    pub async fn ensure_running(&self) -> Result<(), String> {
        if self.ping().await {
            return Ok(());
        }
        let binary = find_daemon_binary()?;
        #[cfg(not(windows))]
        if let Some(parent) = self.fallback.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let mut command = std::process::Command::new(&binary);
        command
            .arg("--foreground")
            .arg("--socket")
            .arg(&self.fallback)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        command
            .spawn()
            .map_err(|err| format!("cannot start the helper ({}): {err}", binary.display()))?;

        for _ in 0..30 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if self.ping().await {
                return Ok(());
            }
        }
        Err(format!(
            "the helper did not start. Binary: {}. Check the daemon log or install the privileged helper.",
            binary.display()
        ))
    }

    #[cfg(unix)]
    async fn request_on(&self, socket: &Path, request: &Request) -> Result<Response, String> {
        let stream = tokio::net::UnixStream::connect(socket)
            .await
            .map_err(|err| format!("{}: {err}", socket.display()))?;
        request_stream(stream, request).await
    }

    #[cfg(windows)]
    async fn request_on(&self, socket: &Path, request: &Request) -> Result<Response, String> {
        use tokio::net::windows::named_pipe::ClientOptions;
        let stream = ClientOptions::new()
            .open(socket)
            .map_err(|err| format!("{}: {err}", socket.display()))?;
        request_stream(stream, request).await
    }

    #[cfg(not(any(unix, windows)))]
    async fn request_on(&self, _socket: &Path, _request: &Request) -> Result<Response, String> {
        Err("no IPC transport for this operating system".into())
    }
}

async fn request_stream<S>(stream: S, request: &Request) -> Result<Response, String>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut encoded = serde_json::to_string(request).map_err(|err| err.to_string())?;
    encoded.push('\n');
    write_half
        .write_all(encoded.as_bytes())
        .await
        .map_err(|err| err.to_string())?;
    write_half.flush().await.map_err(|err| err.to_string())?;

    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    let read = tokio::time::timeout(Duration::from_secs(20), reader.read_line(&mut line))
        .await
        .map_err(|_| "daemon response timed out".to_string())?
        .map_err(|err| err.to_string())?;
    if read == 0 {
        return Err("daemon closed the connection".into());
    }
    let response: Response = serde_json::from_str(line.trim()).map_err(|err| err.to_string())?;
    match response {
        Response::Error { message, .. } => Err(message),
        other => Ok(other),
    }
}

pub fn find_daemon_binary() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let mut candidates = Vec::new();
    if let Some(dir) = exe.parent() {
        candidates.push(dir.join(if cfg!(windows) {
            "z2-daemon.exe"
        } else {
            "z2-daemon"
        }));
        candidates.push(dir.join("z2-daemon"));
        candidates.push(dir.join("../Resources/z2-daemon"));
        candidates.push(dir.join("../Resources/bin/z2-daemon"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target/debug")
            .join(if cfg!(windows) {
                "z2-daemon.exe"
            } else {
                "z2-daemon"
            }),
    );
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target/release")
            .join(if cfg!(windows) {
                "z2-daemon.exe"
            } else {
                "z2-daemon"
            }),
    );
    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("z2-daemon binary not found. Reinstall the app or build the workspace.".into())
}
