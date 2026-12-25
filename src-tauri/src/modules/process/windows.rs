//! Resolve the current user's registered Codex desktop app, including Store updates.
use super::client_processes;
use serde::Deserialize;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn desktop_name(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        name.eq_ignore_ascii_case("ChatGPT.exe") || name.eq_ignore_ascii_case("Codex.exe")
    })
}

fn store_path(path: &Path) -> bool {
    path.iter().any(|part| part.eq_ignore_ascii_case("WindowsApps"))
}

pub(super) fn is_desktop_path(path: &Path) -> bool {
    if !desktop_name(path) {
        return false;
    }
    let lower = path.to_string_lossy().to_ascii_lowercase().replace('/', "\\");
    if store_path(path) {
        return (lower.contains(r"\windowsapps\openai.codex_")
            || lower.contains(r"\windowsapps\openai.codexbeta_"))
            && !lower.contains(r"\resources\");
    }
    // A CLI binary may have exactly the same filename as the desktop client.
    (lower.ends_with(r"\codex.exe") || lower.contains(r"\codex\"))
        && is_gui_exe(path)
}

pub fn validate_desktop_path(value: &str) -> Result<(), String> {
    let path = Path::new(value);
    if path.is_absolute() && desktop_name(path) && is_gui_exe(path) {
        Ok(())
    } else {
        Err("请选择 Codex 桌面客户端的 Codex.exe 或 ChatGPT.exe，不能选择命令行程序".into())
    }
}

// As in Cockpit Tools, reject console executables and DLLs even if named Codex.exe.
fn is_gui_exe(path: &Path) -> bool {
    let check = || -> std::io::Result<bool> {
        let mut file = std::fs::File::open(path)?;
        let mut dos = [0; 64];
        file.read_exact(&mut dos)?;
        if &dos[..2] != b"MZ" {
            return Ok(false);
        }
        let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap());
        file.seek(SeekFrom::Start(offset.into()))?;
        let mut pe = [0; 94];
        file.read_exact(&mut pe)?;
        Ok(&pe[..4] == b"PE\0\0"
            && matches!(u16::from_le_bytes([pe[24], pe[25]]), 0x10b | 0x20b)
            && u16::from_le_bytes([pe[92], pe[93]]) == 2
            && u16::from_le_bytes([pe[22], pe[23]]) & 0x2000 == 0)
    };
    check().unwrap_or(false)
}

const PACKAGE_QUERY: &str = include_str!("discover_codex.ps1");

#[derive(Deserialize)]
#[serde(untagged)]
enum Candidate {
    Package(Package),
    Local { local: String },
}

#[derive(Deserialize)]
struct Package {
    family: String,
    root: PathBuf,
    apps: Vec<Application>,
}

#[derive(Deserialize)]
struct Application {
    id: String,
    exe: String,
}

#[derive(Clone)]
pub struct Desktop {
    exe: PathBuf,
    app_id: Option<String>,
}

impl Package {
    fn desktop(self) -> Option<Desktop> {
        let mut apps = self.apps.into_iter().filter(|app| {
            let relative = Path::new(&app.exe);
            !app.id.is_empty()
                && !app.id.eq_ignore_ascii_case("Skydive")
                && desktop_name(relative)
                && relative.components().all(|c| matches!(c, std::path::Component::Normal(_)))
                && !relative.iter().any(|part| part.eq_ignore_ascii_case("resources"))
        });
        let app = apps.next()?;
        if apps.next().is_some() || !self.root.is_absolute() {
            return None;
        }
        Some(Desktop {
            exe: self.root.join(app.exe.replace('/', "\\")),
            app_id: Some(format!("{}!{}", self.family, app.id)),
        })
    }
}

async fn discovery(root: &Path) -> Result<Vec<Desktop>, String> {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let shell = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut query = tokio::process::Command::new(shell);
    query
        .args(["-NoProfile", "-NonInteractive", "-Command", PACKAGE_QUERY])
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(15), query.output())
        .await
        .map_err(|_| "查询 Codex 桌面程序超时")?
        .map_err(|e| format!("无法查询 Codex 桌面程序: {e}"))?;
    if !output.status.success() {
        return Err(format!("读取 Codex 应用注册信息失败 ({})", output.status));
    }
    let output = String::from_utf8_lossy(&output.stdout);
    let mut targets = Vec::new();
    for line in output.lines().filter(|s| !s.trim().is_empty()) {
        let candidate = match serde_json::from_str::<Candidate>(line) {
            Ok(Candidate::Package(package)) => package.desktop().filter(|d| is_gui_exe(&d.exe)),
            Ok(Candidate::Local { local }) => Desktop::direct(PathBuf::from(local.trim_matches('"'))),
            Err(_) => continue,
        };
        if let Some(target) = candidate {
            targets.push(target);
        }
    }
    Ok(targets)
}

impl Desktop {
    fn direct(exe: PathBuf) -> Option<Self> {
        if store_path(&exe) || !exe.is_absolute() || !desktop_name(&exe) || !is_gui_exe(&exe) {
            return None;
        }
        Some(Self { exe, app_id: None })
    }

    fn local() -> Option<Self> {
        let local = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs"));
        let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
        [local, program_files].into_iter().flatten().find_map(|dir| {
            [r"Codex\Codex.exe", r"OpenAI\Codex\Codex.exe", r"Codex\ChatGPT.exe"]
                .into_iter()
                .find_map(|file| Self::direct(dir.join(file)))
        })
    }

    pub(super) fn matches(&self, path: &Path) -> bool {
        let normalize = |p: &Path| {
            p.to_string_lossy().replace('/', "\\").trim_start_matches(r"\\?\").to_ascii_lowercase()
        };
        desktop_name(path) && normalize(&self.exe) == normalize(path)
    }

    fn command(&self, root: &Path) -> Command {
        if let Some(id) = &self.app_id {
            let mut explorer = Command::new(root.join("explorer.exe"));
            explorer.arg(format!(r"shell:AppsFolder\{id}"));
            explorer
        } else {
            Command::new(&self.exe)
        }
    }

    fn running(&self) -> bool {
        client_processes()
            .processes()
            .values()
            .filter_map(|p| p.exe())
            .any(|exe| self.matches(exe))
    }

    pub(super) async fn launch(&self) -> Result<(), String> {
        let root = system_root()?;
        self.command(&root)
            .spawn()
            .map_err(|e| format!("启动 Codex 桌面程序失败: {e}"))?;
        // Explorer's own PID does not confirm the client was created.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(12);
        while tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if self.running() {
                return Ok(());
            }
        }
        Err("未检测到 Codex 桌面进程，请在设置中检查桌面程序路径".into())
    }
}

fn system_root() -> Result<PathBuf, String> {
    std::env::var_os("SystemRoot").map(PathBuf::from).ok_or("未找到 Windows 系统目录".into())
}

pub(super) async fn resolve(configured: &str) -> Result<Desktop, String> {
    let preferred = Path::new(configured.trim().trim_matches('"'));
    if let Some(target) = Desktop::direct(preferred.to_owned()) {
        return Ok(target);
    }
    let probe = discovery(&system_root()?).await;
    let mut targets = probe.as_deref().unwrap_or_default().iter();
    if let Some(selected) = targets.clone().find(|d| d.matches(preferred)) {
        return Ok(selected.clone());
    }
    let system = client_processes();
    for exe in system.processes().values().filter_map(|p| p.exe()) {
        if let Some(target) = targets.clone().find(|d| d.matches(exe)) {
            return Ok(target.clone());
        }
        if is_desktop_path(exe) {
            if let Some(target) = Desktop::direct(exe.to_owned()) {
                return Ok(target);
            }
        }
    }
    targets.next().cloned().or_else(Desktop::local).ok_or_else(|| {
        let reason = probe.err().unwrap_or_else(|| "未找到 Codex 桌面程序".into());
        format!("{reason}，请在设置中选择桌面程序路径")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(apps: &[(&str, &str)]) -> Package {
        Package {
            family: "OpenAI.Codex_publisher".into(),
            root: r"C:\Program Files\WindowsApps\OpenAI.Codex_1__publisher".into(),
            apps: apps.iter()
                .map(|&(id, exe)| Application { id: id.into(), exe: exe.into() })
                .collect(),
        }
    }

    #[test]
    fn uses_registered_gui_id_without_starting_a_terminal() {
        let target = package(&[
            ("Skydive", "app/ChatGPT.exe"),
            ("Runner", "app/resources/codex-command-runner.exe"),
            ("MainDesktop", "app/ChatGPT.exe"),
        ])
        .desktop()
        .unwrap();
        assert!(is_desktop_path(&target.exe));
        let command = target.command(Path::new(r"C:\Windows"));
        assert_eq!(command.get_program(), r"C:\Windows\explorer.exe");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [r"shell:AppsFolder\OpenAI.Codex_publisher!MainDesktop"]
        );
    }

    #[test]
    fn handles_moved_packages_and_nested_gui_paths() {
        let mut moved = package(&[("App", "desktop/bin/Codex.exe")]);
        moved.root = r"D:\WindowsApps\OpenAI.Codex_9__publisher".into();
        let target = moved.desktop().unwrap();
        assert!(target.matches(Path::new(
            r"\\?\D:\WindowsApps\OpenAI.Codex_9__publisher\Desktop\bin\CODEX.EXE"
        )));
        assert!(!target.matches(Path::new(r"D:\tools\codex.exe")));
        assert!(package(&[("App", "../Codex.exe")]).desktop().is_none());
        assert!(package(&[("App", r"C:\Codex.exe")]).desktop().is_none());
    }

    #[tokio::test]
    async fn custom_gui_path_wins_and_console_exe_is_rejected() {
        // Minimal test headers, never executed.
        let dir = std::env::temp_dir().join(format!("Codex 自定义 {}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Codex.exe");
        let mut bytes = [0u8; 158];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 64;
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
        bytes[156] = 3;
        std::fs::write(&exe, bytes).unwrap();
        assert!(validate_desktop_path(exe.to_str().unwrap()).is_err());
        bytes[156] = 2;
        std::fs::write(&exe, bytes).unwrap();
        let target = resolve(exe.to_str().unwrap()).await.unwrap();
        assert!(target.matches(&exe));
        assert_eq!(target.command(Path::new(r"C:\Windows")).get_program(), exe);
        std::fs::remove_file(exe).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn rejects_ambiguous_or_non_desktop_entries() {
        let ambiguous = package(&[("App", "app/ChatGPT.exe"), ("Other", "app/ChatGPT.exe")]);
        let non_gui = package(&[("Skydive", "app/ChatGPT.exe"), ("Cli", "app/resources/codex.exe")]);
        assert!(ambiguous.desktop().is_none());
        assert!(non_gui.desktop().is_none());
        assert!(!is_desktop_path(Path::new(
            r"C:\Program Files\WindowsApps\OpenAI.ChatGPT_1\app\ChatGPT.exe"
        )));
        assert!(!is_desktop_path(Path::new(r"C:\bin\codex.exe")));
        assert!(!is_gui_exe(&std::env::current_exe().unwrap()));
    }

    #[tokio::test]
    #[ignore = "requires a running Windows Store Codex desktop client"]
    async fn resolves_live_desktop_without_restarting_it() {
        let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let target = resolve("").await.unwrap();
        println!("{:?}", target.command(&root));
        assert!(target.running());
    }
}
