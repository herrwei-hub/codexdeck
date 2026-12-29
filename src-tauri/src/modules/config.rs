//! CodexDeck local configuration.

use crate::models::AppConfig;
use crate::modules::{paths, store};
use codexdeck_base::modules::atomic_write;
use std::fs;

pub fn load() -> AppConfig {
    let Ok(path) = paths::app_config_path() else {
        return AppConfig::default();
    };
    let Ok(content) = fs::read_to_string(path) else {
        return AppConfig::default();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save(config: &AppConfig) -> Result<(), String> {
    let path = paths::app_config_path()?;
    let content = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    atomic_write::write_string_atomic(&path, &content)
}

pub fn effective_auth_store() -> String {
    let config = load();
    if config.auth_store == "auto" {
        store::detect_auth_store(&paths::codex_home()).to_string()
    } else {
        config.auth_store
    }
}
