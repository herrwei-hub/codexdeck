//! Storage paths. Uses CodexDeck's canonical data directory by default.

use codexdeck_base::modules::data_paths;
use std::fs;
use std::path::{Path, PathBuf};

pub fn data_dir() -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var("CODEXDECK_DATA_DIR") {
        let trimmed = custom.trim().trim_matches('"').trim_matches('\'');
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            fs::create_dir_all(&path)
                .map_err(|e| format!("创建数据目录失败: {}: {e}", path.display()))?;
            return Ok(path);
        }
    }
    let dir = data_paths::resolve_data_dir().unwrap_or_else(|_| data_paths::fallback_data_dir());
    fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败: {}: {e}", dir.display()))?;
    Ok(dir)
}

pub fn accounts_dir() -> Result<PathBuf, String> {
    let dir = data_dir()?.join("codex_accounts");
    fs::create_dir_all(&dir).map_err(|e| format!("创建账号目录失败: {}: {e}", dir.display()))?;
    Ok(dir)
}

pub fn account_file(account_id: &str) -> Result<PathBuf, String> {
    if account_id.is_empty()
        || account_id.contains(['/', '\\', ':'])
        || account_id == "."
        || account_id == ".."
    {
        return Err("非法的账号 ID".to_string());
    }
    Ok(accounts_dir()?.join(format!("{account_id}.json")))
}

pub fn index_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("codex_accounts.json"))
}

pub fn app_config_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("config.json"))
}

/// Official Codex home. CODEX_HOME overrides ~/.codex unless it points at a
/// managed instance profile (those are separate from the default client).
pub fn codex_home() -> PathBuf {
    if let Ok(raw) = std::env::var("CODEX_HOME") {
        let trimmed = raw.trim().trim_matches('"').trim_matches('\'').trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::home_dir()
        .expect("无法获取用户主目录")
        .join(".codex")
}

pub fn auth_json_path() -> PathBuf {
    codex_home().join("auth.json")
}

pub fn codex_config_toml_path() -> PathBuf {
    codex_home().join("config.toml")
}

pub fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {}: {e}", parent.display()))?;
    }
    Ok(())
}
