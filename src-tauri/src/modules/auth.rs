//! Projection of a managed Codex account into the official client credential store.
//! Preserves the official Codex `auth.json` shape and macOS Keychain account naming.

use crate::models::CodexAccount;
use crate::modules::{oauth, paths};
use codexdeck_base::modules::atomic_write;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const CODEX_KEYCHAIN_SERVICE: &str = "Codex Auth";

fn keychain_account(base_dir: &Path) -> String {
    let resolved = fs::canonicalize(base_dir).unwrap_or_else(|_| base_dir.to_path_buf());
    let digest = Sha256::digest(resolved.to_string_lossy().as_bytes());
    format!("cli|{}", &format!("{digest:x}")[..16])
}

pub fn build_auth_file_value(account: &CodexAccount) -> Result<Value, String> {
    if account.is_api_key_auth() {
        let key = account
            .openai_api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or("API Key 账号缺少 OPENAI_API_KEY")?;
        return Ok(json!({
            "auth_mode": "apikey",
            "OPENAI_API_KEY": key,
        }));
    }
    if account.tokens.access_token.trim().is_empty() {
        return Err("OAuth 账号缺少 access_token，无法写入凭据".to_string());
    }
    let has_oauth_envelope = !account.tokens.id_token.trim().is_empty()
        || account.tokens.refresh_token.is_some();
    if !has_oauth_envelope {
        return Ok(json!({
            "OPENAI_API_KEY": null,
            "personal_access_token": account.tokens.access_token,
        }));
    }
    // Reject mismatched workspace identities from the token pair before writing:
    // Codex Desktop treats a stale ChatGPT-Account-Id as a relogin / workspace error.
    let access_account_id = oauth::extract_chatgpt_account_id_from_token(&account.tokens.access_token);
    let id_account_id = oauth::extract_chatgpt_account_id_from_token(&account.tokens.id_token);
    if let (Some(access_id), Some(id_id)) = (access_account_id.as_deref(), id_account_id.as_deref()) {
        if access_id != id_id {
            return Err(format!(
                "Codex OAuth 授权账号不一致，已取消写入: id_token_account_id={id_id}, access_token_account_id={access_id}"
            ));
        }
    }
    let workspace_id = access_account_id
        .or(id_account_id)
        .or_else(|| account.account_id.clone());
    let last_refresh = account
        .token_updated_at
        .and_then(|ts| chrono::DateTime::<chrono::Utc>::from_timestamp(ts, 0))
        .and_then(|dt| serde_json::to_value(dt).ok());
    Ok(json!({
        "auth_mode": "chatgpt",
        "openai_api_key": null,
        "last_refresh": last_refresh,
        "tokens": {
            "id_token": account.tokens.id_token,
            "access_token": account.tokens.access_token,
            "refresh_token": account.tokens.refresh_token,
            "account_id": workspace_id,
        },
    }))
}

fn write_auth_json_value(auth_path: &Path, value: &Value) -> Result<(), String> {
    let content = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    atomic_write::write_secret_string_atomic(auth_path, &content)?;
    restrict_permissions(auth_path);
    Ok(())
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}

#[cfg(target_os = "macos")]
fn write_keyring(base_dir: &Path, payload: &Value) -> Result<(), String> {
    let secret = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let output = std::process::Command::new("security")
        .arg("add-generic-password")
        .arg("-U")
        .arg("-s")
        .arg(CODEX_KEYCHAIN_SERVICE)
        .arg("-a")
        .arg(keychain_account(base_dir))
        .arg("-w")
        .arg(&secret)
        .output()
        .map_err(|e| format!("执行 security 命令失败: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "写入 macOS Keychain 失败: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn write_keyring(base_dir: &Path, payload: &Value) -> Result<(), String> {
    let secret = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let entry = keyring::Entry::new(CODEX_KEYCHAIN_SERVICE, &keychain_account(base_dir))
        .map_err(|e| format!("访问系统凭据库失败: {e}"))?;
    entry
        .set_password(&secret)
        .map_err(|e| format!("写入系统凭据库失败: {e}"))
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn write_keyring(_base_dir: &Path, _payload: &Value) -> Result<(), String> {
    Err("当前平台不支持系统凭据库".to_string())
}

pub fn write_credentials(account: &CodexAccount, mode: &str) -> Result<&'static str, String> {
    let base_dir = paths::codex_home();
    let auth_path = base_dir.join("auth.json");
    let value = build_auth_file_value(account)?;
    paths::ensure_parent(&auth_path)?;

    match mode {
        "file" => {
            write_auth_json_value(&auth_path, &value)?;
            Ok("file")
        }
        "keyring" => {
            write_keyring(&base_dir, &value)?;
            let _ = fs::remove_file(&auth_path);
            Ok("keyring")
        }
        "auto" => match write_keyring(&base_dir, &value) {
            Ok(()) => {
                let _ = fs::remove_file(&auth_path);
                Ok("auto:keyring")
            }
            Err(_) => {
                write_auth_json_value(&auth_path, &value)?;
                Ok("auto:file")
            }
        },
        "ephemeral" => Err("CODEX_AUTH_STORE_EPHEMERAL".to_string()),
        _ => {
            write_auth_json_value(&auth_path, &value)?;
            Ok("file")
        }
    }
}

/// Keep config.toml's `openai_base_url` consistent with API Key accounts.
pub fn sync_config_toml(account: &CodexAccount) -> Result<(), String> {
    let path = paths::codex_config_toml_path();
    if !path.exists() {
        return Ok(());
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取 config.toml 失败: {e}"))?;
    let mut doc: toml_edit::Document = content
        .parse()
        .map_err(|e| format!("解析 config.toml 失败: {e}"))?;
    let desired = account.api_base_url.as_deref().filter(|s| !s.trim().is_empty());
    let current = doc
        .get("openai_base_url")
        .and_then(|item| item.as_str())
        .map(str::to_string);
    if current.as_deref() == desired {
        return Ok(());
    }
    match desired {
        Some(url) => doc["openai_base_url"] = toml_edit::value(url),
        None => {
            doc.as_table_mut().remove("openai_base_url");
        }
    }
    atomic_write::write_string_atomic(&path, &doc.to_string())
}

pub fn read_current_auth_json() -> Option<Value> {
    let content = fs::read_to_string(paths::auth_json_path()).ok()?;
    serde_json::from_str(&content).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CodexTokens;
    use base64::Engine;

    fn fake_jwt(claims: Value) -> String {
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&claims).unwrap());
        format!("eyJhbGciOiJub25lIn0.{payload}.sig")
    }

    #[test]
    fn auth_json_uses_live_workspace_id_from_access_token() {
        let access = fake_jwt(json!({
            "exp": 9999999999i64,
            "https://api.openai.com/auth": { "chatgpt_account_id": "acc_new_workspace" }
        }));
        let id_token = fake_jwt(json!({
            "https://api.openai.com/auth": { "chatgpt_account_id": "acc_new_workspace" }
        }));
        let mut account = oauth::build_account(CodexTokens {
            access_token: access,
            id_token,
            refresh_token: Some("rt".into()),
        })
        .unwrap();
        assert_eq!(account.account_id.as_deref(), Some("acc_new_workspace"));
        // Simulate stale metadata left by an earlier switch.
        account.account_id = Some("acc_old_workspace".into());
        oauth::sync_identity_from_tokens(&mut account);
        let value = build_auth_file_value(&account).unwrap();
        assert_eq!(
            value.pointer("/tokens/account_id").and_then(|v| v.as_str()),
            Some("acc_new_workspace")
        );
    }

    #[test]
    fn auth_json_rejects_mismatched_workspace_identities() {
        let account = oauth::build_account(CodexTokens {
            access_token: fake_jwt(json!({
                "https://api.openai.com/auth": { "chatgpt_account_id": "acc_a" }
            })),
            id_token: fake_jwt(json!({
                "https://api.openai.com/auth": { "chatgpt_account_id": "acc_b" }
            })),
            refresh_token: Some("rt".into()),
        })
        .unwrap();
        assert!(build_auth_file_value(&account).is_err());
    }
}
