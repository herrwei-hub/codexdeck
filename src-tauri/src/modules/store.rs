//! Local Codex account store: index + AES-256-GCM encrypted account details.
//! Stores accounts in `codex_accounts.json` index and `codex_accounts/*.json` files.

use crate::models::{CodexAccount, CodexAccountIndex, CodexAccountSummary};
use crate::modules::paths;
use aes_gcm::{Aes256Gcm, KeyInit};
use cockpit_core::modules::account_file_crypto as crypto;
use cockpit_core::modules::atomic_write;
use std::fs;
use std::path::Path;

const KEY_FILE: &str = "secure-account-storage.key";
const ENVELOPE_KIND: &str = "codex_account";

fn cipher() -> Result<Aes256Gcm, String> {
    let key_path = paths::data_dir()?.join(KEY_FILE);
    let key = if key_path.exists() {
        crypto::read_key(&key_path)?
    } else {
        crypto::read_or_create_key_at(&key_path)?
    };
    Ok(Aes256Gcm::new_from_slice(&key).map_err(|e| format!("初始化加密器失败: {e}"))?)
}

fn parse_account_json(content: &str) -> Result<CodexAccount, String> {
    let value: serde_json::Value =
        serde_json::from_str(content).map_err(|e| format!("解析账号 JSON 失败: {e}"))?;
    if value.get("algorithm").and_then(|v| v.as_str()) == Some("AES-256-GCM") {
        let envelope: crypto::SecureAccountEnvelope =
            serde_json::from_value(value).map_err(|e| format!("解析加密账号失败: {e}"))?;
        return crypto::decrypt_envelope(&envelope, cipher()?);
    }
    serde_json::from_value(value).map_err(|e| format!("解析账号详情失败: {e}"))
}

pub fn load_account_index() -> CodexAccountIndex {
    let Ok(path) = paths::index_path() else {
        return CodexAccountIndex::default();
    };
    if !path.exists() {
        return CodexAccountIndex::default();
    }
    let content = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) => {
            eprintln!("[CodexDeck][WARN] 读取账号索引失败: {error}");
            return CodexAccountIndex::default();
        }
    };
    match serde_json::from_str::<CodexAccountIndex>(&content) {
        Ok(index) => index,
        Err(error) => {
            eprintln!("[CodexDeck][WARN] 解析账号索引失败: {error}");
            CodexAccountIndex::default()
        }
    }
}

pub fn save_account_index(index: &CodexAccountIndex) -> Result<(), String> {
    let path = paths::index_path()?;
    let content = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    atomic_write::write_string_atomic(&path, &content)
}

pub fn load_account(account_id: &str) -> Result<Option<CodexAccount>, String> {
    let path = paths::account_file(account_id)?;
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取账号详情失败: {e}"))?;
    let account = parse_account_json(&content)?;
    Ok(Some(account))
}

pub fn save_account(account: &CodexAccount) -> Result<(), String> {
    let path = paths::account_file(&account.id)?;
    let plaintext = serde_json::to_vec(account).map_err(|e| format!("序列化账号失败: {e}"))?;
    let encrypted = crypto::serialize_with_cipher(ENVELOPE_KIND, &plaintext, cipher()?)?;
    atomic_write::write_secret_string_atomic(&path, &encrypted)
}

fn rebuild_index_from_details(current_id: Option<String>) -> Result<CodexAccountIndex, String> {
    let dir = paths::accounts_dir()?;
    let mut accounts = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("读取账号目录失败: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(account) = parse_account_json(&content) {
            accounts.push(CodexAccountSummary {
                id: account.id,
                email: account.email,
                plan_type: account.plan_type,
                created_at: account.created_at,
                last_used: account.last_used,
            });
        }
    }
    accounts.sort_by(|a, b| b.last_used.cmp(&a.last_used).then(a.email.cmp(&b.email)));
    Ok(CodexAccountIndex {
        version: "1".to_string(),
        accounts,
        current_account_id: current_id,
    })
}

pub fn list_accounts() -> Result<Vec<CodexAccount>, String> {
    let index = load_account_index();
    let mut accounts = Vec::new();
    for summary in &index.accounts {
        if let Some(account) = load_account(&summary.id)? {
            accounts.push(account);
        }
    }
    if accounts.is_empty() {
        // Index missing or stale: recover from account detail files.
        let dir = paths::accounts_dir()?;
        for entry in fs::read_dir(&dir).map_err(|e| format!("读取账号目录失败: {e}"))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            if let Ok(account) = parse_account_json(&content) {
                accounts.push(account);
            }
        }
        if !accounts.is_empty() {
            accounts.sort_by(|a, b| b.last_used.cmp(&a.last_used).then(a.email.cmp(&b.email)));
            let current = index.current_account_id.clone();
            save_account_index(&CodexAccountIndex {
                accounts: accounts
                    .iter()
                    .map(|a| CodexAccountSummary {
                        id: a.id.clone(),
                        email: a.email.clone(),
                        plan_type: a.plan_type.clone(),
                        created_at: a.created_at,
                        last_used: a.last_used,
                    })
                    .collect(),
                current_account_id: current,
                version: "1".to_string(),
            })?;
        }
    }
    accounts.sort_by(|a, b| b.last_used.cmp(&a.last_used).then(a.email.cmp(&b.email)));
    Ok(accounts)
}

pub fn get_current_account() -> Result<Option<CodexAccount>, String> {
    let current_id = load_account_index().current_account_id;
    match current_id {
        Some(id) => load_account(&id),
        None => Ok(None),
    }
}

pub fn upsert_account(account: &CodexAccount) -> Result<(), String> {
    save_account(account)?;
    let mut index = load_account_index();
    let summary = CodexAccountSummary {
        id: account.id.clone(),
        email: account.email.clone(),
        plan_type: account.plan_type.clone(),
        created_at: account.created_at,
        last_used: account.last_used,
    };
    if let Some(existing) = index.accounts.iter_mut().find(|item| item.id == account.id) {
        *existing = summary;
    } else {
        index.accounts.push(summary);
    }
    save_account_index(&index)
}

pub fn set_current_account_id(account_id: &str) -> Result<(), String> {
    let mut index = load_account_index();
    index.current_account_id = Some(account_id.to_string());
    save_account_index(&index)
}

pub fn delete_account(account_id: &str) -> Result<(), String> {
    let path = paths::account_file(account_id)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除账号失败: {e}"))?;
    }
    let mut index = load_account_index();
    index.accounts.retain(|item| item.id != account_id);
    if index.current_account_id.as_deref() == Some(account_id) {
        index.current_account_id = index.accounts.first().map(|item| item.id.clone());
    }
    save_account_index(&index)
}

pub fn sync_index_from_details() -> Result<CodexAccountIndex, String> {
    let current = load_account_index().current_account_id;
    let index = rebuild_index_from_details(current)?;
    save_account_index(&index)?;
    Ok(index)
}

/// Detect the credential store configured by the official Codex client.
pub fn detect_auth_store(codex_home: &Path) -> &'static str {
    let config_path = codex_home.join("config.toml");
    let Ok(content) = fs::read_to_string(&config_path) else {
        return "file";
    };
    let Ok(doc) = content.parse::<toml_edit::Document>() else {
        return "file";
    };
    match doc
        .get("cli_auth_credentials_store")
        .and_then(|item| item.as_str())
    {
        Some("keyring") => "keyring",
        Some("file") => "file",
        Some("ephemeral") => "ephemeral",
        _ => "auto",
    }
}
