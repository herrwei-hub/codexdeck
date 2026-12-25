//! Shared storage paths for CodexDeck.

use std::fs;
use std::path::{Path, PathBuf};

pub const DATA_DIR: &str = ".CodexDeck";
pub const DEV_DATA_DIR: &str = ".CodexDeck_dev";

pub fn is_dev_profile() -> bool {
    std::env::var("CODEXDECK_PROFILE")
        .map(|value| value.trim().eq_ignore_ascii_case("dev"))
        .unwrap_or(false)
}

pub fn environment_data_dir() -> Option<PathBuf> {
    std::env::var("CODEXDECK_DATA_DIR")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn preference_path(home: &Path, dev: bool) -> PathBuf {
    home.join(if dev {
        ".CodexDeck_dev-data-root.json"
    } else {
        ".CodexDeck-data-root.json"
    })
}

pub fn read_data_dir_preference() -> Result<Option<PathBuf>, String> {
    let home = dirs::home_dir().ok_or("无法获取用户主目录")?;
    let path = preference_path(&home, is_dev_profile());
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("读取数据目录设置失败 ({}): {e}", path.display()))?;
    let selected: Option<PathBuf> = serde_json::from_str(&content)
        .map_err(|e| format!("数据目录设置无效 ({}): {e}", path.display()))?;
    if selected.as_ref().is_some_and(|p| !p.is_absolute()) {
        return Err("数据目录设置必须是绝对路径".to_string());
    }
    Ok(selected)
}

pub fn save_data_dir_preference(selected: Option<&Path>) -> Result<(), String> {
    if let Some(directory) = selected {
        if !directory.is_absolute() {
            return Err("数据目录必须是绝对路径".into());
        }
        let metadata = fs::metadata(directory)
            .map_err(|e| format!("无法访问数据目录 ({}): {e}", directory.display()))?;
        if !metadata.is_dir() {
            return Err(format!("选中的路径不是目录: {}", directory.display()));
        }
    }
    let home = dirs::home_dir().ok_or("无法获取用户主目录")?;
    let path = preference_path(&home, is_dev_profile());
    let content = serde_json::to_string(&selected).map_err(|e| e.to_string())?;
    crate::modules::atomic_write::write_string_atomic(&path, &content)
}

pub fn resolve_data_dir() -> Result<PathBuf, String> {
    if let Some(path) = environment_data_dir() {
        return Ok(path);
    }
    if let Some(path) = read_data_dir_preference()? {
        return Ok(path);
    }
    let home = dirs::home_dir().ok_or("无法获取用户主目录")?;
    Ok(home.join(if is_dev_profile() {
        DEV_DATA_DIR
    } else {
        DATA_DIR
    }))
}

pub fn fallback_data_dir() -> PathBuf {
    resolve_data_dir().unwrap_or_else(|_| {
        dirs::home_dir()
            .unwrap_or_default()
            .join(if is_dev_profile() { DEV_DATA_DIR } else { DATA_DIR })
    })
}
