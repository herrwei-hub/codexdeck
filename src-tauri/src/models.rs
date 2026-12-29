//! CodexDeck data models.
//! Field names stay compatible with Codex account JSON files so existing
//! account data can be imported into CodexDeck's data directory without migration.

use crate::modules::oauth;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CodexAuthMode {
    #[default]
    OAuth,
    Apikey,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CodexTokens {
    #[serde(default)]
    pub id_token: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkydiveUsage {
    pub remaining_percent: f64,
    pub is_trial: bool,
    pub reset_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CodexQuota {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skydive: Option<SkydiveUsage>,
    #[serde(default)]
    pub hourly_percentage: i32,
    #[serde(default)]
    pub hourly_reset_time: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly_window_minutes: Option<i64>,
    #[serde(default)]
    pub weekly_percentage: i32,
    #[serde(default)]
    pub weekly_reset_time: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekly_window_minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_credits_available: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodexQuotaErrorInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodexAccount {
    pub id: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub auth_mode: CodexAuthMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openai_api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_active_until: Option<String>,
    #[serde(default)]
    pub tokens: CodexTokens,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_generation: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_updated_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_reauth: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reauth_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota: Option<CodexQuota>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_error: Option<CodexQuotaErrorInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_updated_at: Option<i64>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub last_used: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_switched_at: Option<i64>,
}

impl CodexAccount {
    pub fn is_api_key_auth(&self) -> bool {
        self.auth_mode == CodexAuthMode::Apikey || self.openai_api_key.is_some()
    }

    pub fn is_expired(&self) -> bool {
        if self.is_api_key_auth() {
            return false;
        }
        if self.requires_reauth == Some(true) {
            return true;
        }
        match self.authorization_status.as_deref() {
            Some("expired") | Some("revoked") | Some("unauthorized") => return true,
            _ => {}
        }
        if self.tokens.access_token.trim().is_empty() {
            return true;
        }
        oauth::jwt_expiration(&self.tokens.access_token)
            .is_some_and(|exp| exp <= now_seconds() + 300)
    }

    pub fn touch_switch(&mut self) {
        let now = now_seconds();
        self.last_used = now;
        self.last_switched_at = Some(now);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodexAccountSummary {
    pub id: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub plan_type: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub last_used: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodexAccountIndex {
    #[serde(default = "default_index_version")]
    pub version: String,
    #[serde(default)]
    pub accounts: Vec<CodexAccountSummary>,
    #[serde(default)]
    pub current_account_id: Option<String>,
}

impl Default for CodexAccountIndex {
    fn default() -> Self {
        Self {
            version: default_index_version(),
            accounts: Vec::new(),
            current_account_id: None,
        }
    }
}

fn default_index_version() -> String {
    "1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default)]
    pub account_sort: AccountSort,
    #[serde(default)]
    pub default_window_size: Option<tauri::LogicalSize<u32>>,
    #[serde(default = "default_true")]
    pub show_skydive: bool,
    /// Launch the official Codex client automatically after switching.
    #[serde(default = "default_true")]
    pub launch_on_switch: bool,
    /// "desktop" | "cli" — which official Codex client to launch after switching.
    #[serde(default = "default_launch_mode")]
    pub launch_mode: String,
    #[serde(default)]
    pub codex_app_path: String,
    /// "ask" | "tray" | "quit" — what closing the main window does.
    /// "ask" shows a first-time chooser, which can persist the choice.
    #[serde(default = "default_close_behavior")]
    pub close_behavior: String,
    /// "auto" | "file" | "keyring" — mirrors Codex config.toml cli_auth_credentials_store.
    #[serde(default = "default_auth_store")]
    pub auth_store: String,
    #[serde(default = "default_language")]
    pub language: String,
    /// "system" | "dark" | "light" — appearance of the WebView UI.
    #[serde(default = "default_theme")]
    pub theme: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountSort {
    #[default]
    Added,
    Email,
    Alias,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            account_sort: AccountSort::Added,
            default_window_size: None,
            launch_on_switch: true,
            show_skydive: true,
            launch_mode: default_launch_mode(),
            codex_app_path: String::new(),
            close_behavior: default_close_behavior(),
            auth_store: default_auth_store(),
            language: default_language(),
            theme: default_theme(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_launch_mode() -> String {
    "desktop".to_string()
}

fn default_close_behavior() -> String {
    "ask".to_string()
}

fn default_auth_store() -> String {
    "auto".to_string()
}

fn default_language() -> String {
    "zh-CN".to_string()
}

fn default_theme() -> String {
    "system".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthStartResult {
    pub login_id: String,
    pub auth_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchProgress {
    pub account_id: String,
    pub stage: String,
    pub status: String,
    pub progress: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub data_dir: String,
    pub codex_home: String,
    pub auth_store: String,
    pub account_count: usize,
}

pub fn now_seconds() -> i64 {
    chrono::Utc::now().timestamp()
}
