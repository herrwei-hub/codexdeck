//! Detect, stop and launch the official Codex client (CLI or Desktop).

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use sysinfo::{Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::validate_desktop_path;

// Resolve before closing the old process, so a portable installation can be
// restarted from the same path even after its last window has disappeared.
#[derive(Clone)]
pub enum Client {
    Cli,
    #[cfg(windows)]
    Desktop(Result<windows::Desktop, String>),
    #[cfg(not(windows))]
    Desktop,
}

impl Client {
    pub async fn resolve(settings: &crate::models::AppConfig) -> Self {
        if settings.launch_mode == "cli" {
            return Self::Cli;
        }
        #[cfg(windows)]
        return Self::Desktop(windows::resolve(&settings.codex_app_path).await);
        #[cfg(not(windows))]
        Self::Desktop
    }

    pub async fn stop(&self) -> Result<usize, String> {
        let client = self.clone();
        tokio::task::spawn_blocking(move || stop_client(&client, Duration::from_secs(5)))
            .await
            .map_err(|error| format!("停止 Codex 任务失败: {error}"))?
    }

    pub async fn launch(self) -> Result<(), String> {
        match self {
            Self::Cli => launch_codex_cli(),
            #[cfg(windows)]
            Self::Desktop(target) => target?.launch().await,
            #[cfg(not(windows))]
            Self::Desktop => launch_codex_desktop(),
        }
    }
}

fn client_processes() -> System {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    system
}

fn is_codex_process(process: &Process, _client: &Client) -> bool {
    #[cfg(windows)]
    if let Client::Desktop(target) = _client {
        return process.exe().is_some_and(|path| match target {
            Ok(desktop) => desktop.matches(path),
            Err(_) => windows::is_desktop_path(path),
        });
    }
    let name = process.name().to_string_lossy().to_ascii_lowercase();
    let stem = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim_end_matches(".exe");
    stem == "codex" || stem.starts_with("codex-") || stem == "codex app"
}

fn stop_client(client: &Client, timeout: Duration) -> Result<usize, String> {
    let system = client_processes();
    let mut stopped = 0;
    for process in system.processes().values() {
        if is_codex_process(process, client) && process.kill() {
            stopped += 1;
        }
    }
    let deadline = Instant::now() + timeout;
    while client_processes()
        .processes()
        .values()
        .any(|p| is_codex_process(p, client))
    {
        if Instant::now() >= deadline {
            return Err("Codex 未能退出，请手动关闭后重试".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(stopped)
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_codex_cli_path() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("CODEXDECK_CODEX_PATH") {
        let path = PathBuf::from(custom.trim());
        if path.is_file() {
            return Some(path);
        }
    }
    #[cfg(target_os = "windows")]
    {
        find_in_path("codex.exe").or_else(|| find_in_path("codex.cmd"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        find_in_path("codex")
    }
}

#[cfg(target_os = "macos")]
fn find_macos_desktop_app() -> Option<PathBuf> {
    for path in ["/Applications/Codex.app", "/Applications/ChatGPT.app"] {
        let candidate = PathBuf::from(path);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn spawn_windows_start(args: &[&str]) -> Result<(), String> {
    let mut joined = String::from("start \"\"");
    for arg in args {
        if arg.contains(' ') && !arg.starts_with('"') {
            joined.push_str(&format!(" \"{arg}\""));
        } else {
            joined.push(' ');
            joined.push_str(arg);
        }
    }
    Command::new("cmd")
        .args(["/C", &joined])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动 Codex 失败: {e}"))
}

/// Launch the official Codex CLI in a new terminal window.
pub fn launch_codex_cli() -> Result<(), String> {
    let cli = resolve_codex_cli_path();
    #[cfg(target_os = "windows")]
    {
        match cli {
            Some(path) => spawn_windows_start(&[path.to_string_lossy().as_ref()]),
            None => spawn_windows_start(&["codex"]),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = match cli {
            Some(path) => Command::new(path),
            None => Command::new("codex"),
        };
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("启动 Codex CLI 失败: {e}"))
    }
    #[cfg(target_os = "linux")]
    {
        let mut cmd = match cli {
            Some(path) => Command::new(path),
            None => Command::new("codex"),
        };
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("启动 Codex CLI 失败: {e}"))
    }
}

/// Launch the official Codex Desktop application.
#[cfg(not(windows))]
fn launch_codex_desktop() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if let Some(app) = find_macos_desktop_app() {
            return Command::new("open")
                .arg("-a")
                .arg(&app)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("启动 Codex 桌面程序失败: {e}"));
        }
        let mut cmd = match resolve_codex_cli_path() {
            Some(path) => Command::new(path),
            None => Command::new("codex"),
        };
        cmd.arg("app")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("启动 Codex 桌面程序失败: {e}"))
    }
    #[cfg(target_os = "linux")]
    {
        let mut cmd = match resolve_codex_cli_path() {
            Some(path) => Command::new(path),
            None => Command::new("codex"),
        };
        cmd.arg("app")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("启动 Codex 桌面程序失败: {e}"))
    }
}
