//! IPC commands exposed to the CodexDeck frontend.

use crate::models::{
    AppConfig, CodexAccount, CodexAuthMode, CodexQuota, CodexTokens, OAuthStartResult, StorageInfo,
};
use crate::modules::{config, oauth, paths, process, quota, store, switch};
use tauri::AppHandle;
use uuid::Uuid;

#[tauri::command]
pub fn list_accounts() -> Result<Vec<CodexAccount>, String> {
    store::list_accounts()
}

#[tauri::command]
pub fn get_current_account() -> Result<Option<CodexAccount>, String> {
    store::get_current_account()
}

#[tauri::command]
pub async fn switch_account(
    app: AppHandle,
    account_id: String,
    launch_after_switch: Option<bool>,
) -> Result<CodexAccount, String> {
    switch::switch_account(&app, &account_id, launch_after_switch).await
}

#[tauri::command]
pub fn add_account_with_token(
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
    email: Option<String>,
) -> Result<CodexAccount, String> {
    let tokens = CodexTokens {
        access_token: access_token.trim().to_string(),
        refresh_token: refresh_token
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        id_token: id_token.unwrap_or_default(),
    };
    if tokens.access_token.is_empty() {
        return Err("access_token 不能为空".to_string());
    }
    let mut account = oauth::build_account(tokens)?;
    if let Some(email) = email.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        account.email = email;
    }
    store::upsert_account(&account)?;
    Ok(account)
}

#[tauri::command]
pub fn add_account_with_api_key(
    api_key: String,
    email: Option<String>,
    api_base_url: Option<String>,
) -> Result<CodexAccount, String> {
    let key = api_key.trim().to_string();
    if key.is_empty() {
        return Err("API Key 不能为空".to_string());
    }
    let now = crate::models::now_seconds();
    let account = CodexAccount {
        id: Uuid::new_v4().to_string(),
        email: email
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("api-key-{}", &Uuid::new_v4().simple().to_string()[..8])),
        auth_mode: CodexAuthMode::Apikey,
        openai_api_key: Some(key),
        api_base_url: api_base_url
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        account_name: None,
        user_id: None,
        account_id: None,
        organization_id: None,
        plan_type: Some("API_KEY".to_string()),
        subscription_active_until: None,
        tokens: CodexTokens::default(),
        token_generation: None,
        token_updated_at: Some(now),
        authorization_status: None,
        requires_reauth: None,
        reauth_reason: None,
        quota: None,
        quota_error: None,
        usage_updated_at: None,
        tags: Vec::new(),
        created_at: now,
        last_used: now,
        last_switched_at: None,
    };
    store::upsert_account(&account)?;
    Ok(account)
}

#[tauri::command]
pub fn import_auth_json(json_content: String, email: Option<String>) -> Result<CodexAccount, String> {
    let account = oauth::parse_auth_json(&json_content, email.as_deref())?;
    store::upsert_account(&account)?;
    Ok(account)
}

#[tauri::command]
pub fn import_from_local() -> Result<CodexAccount, String> {
    let path = oauth::local_auth_json_path();
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("读取本机登录凭据失败 ({}): {e}", path.display()))?;
    let account = oauth::parse_auth_json(&content, None)?;
    store::upsert_account(&account)?;
    Ok(account)
}

#[tauri::command]
pub fn export_accounts() -> Result<String, String> {
    let accounts = store::list_accounts()?;
    serde_json::to_string_pretty(&accounts).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_account(
    account_id: String,
    email: Option<String>,
    account_name: Option<String>,
    tags: Option<Vec<String>>,
) -> Result<CodexAccount, String> {
    let mut account = store::load_account(&account_id)?
        .ok_or_else(|| format!("账号不存在: {account_id}"))?;
    if let Some(email) = email {
        let trimmed = email.trim().to_string();
        if !trimmed.is_empty() {
            account.email = trimmed;
        }
    }
    if let Some(name) = account_name {
        let trimmed = name.trim().to_string();
        account.account_name = if trimmed.is_empty() { None } else { Some(trimmed) };
    }
    if let Some(tags) = tags {
        account.tags = tags.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    }
    store::upsert_account(&account)?;
    Ok(account)
}

#[tauri::command]
pub fn delete_account(account_id: String) -> Result<(), String> {
    store::delete_account(&account_id)
}

#[tauri::command]
pub async fn refresh_quota(account_id: String) -> Result<CodexQuota, String> {
    let mut account = store::load_account(&account_id)?
        .ok_or_else(|| format!("账号不存在: {account_id}"))?;
    quota::fetch_quota(&mut account).await
}

#[tauri::command]
pub async fn refresh_all_quotas() -> Vec<serde_json::Value> {
    quota::refresh_all()
        .await
        .into_iter()
        .map(|(id, result)| match result {
            Ok(value) => serde_json::json!({ "id": id, "ok": true, "quota": value }),
            Err(error) => serde_json::json!({ "id": id, "ok": false, "error": error }),
        })
        .collect()
}

#[tauri::command]
pub fn oauth_start(app: AppHandle) -> Result<OAuthStartResult, String> {
    let opener_app = app.clone();
    oauth::start_oauth_login(move |url| {
        use tauri_plugin_opener::OpenerExt;
        let _ = opener_app.opener().open_url(url, None::<&str>);
    })
}

#[tauri::command]
pub fn oauth_cancel() {
    oauth::cancel_oauth_login();
}

#[tauri::command]
pub fn get_config() -> AppConfig {
    config::load()
}

#[tauri::command]
pub fn save_config(config: AppConfig) -> Result<(), String> {
    #[cfg(windows)]
    if !config.codex_app_path.is_empty() && config.codex_app_path != config::load().codex_app_path {
        process::validate_desktop_path(&config.codex_app_path)?;
    }
    config::save(&config)
}

/// Resolve the close-behaviour chooser. `remember` persists the decision so the
/// dialog is only shown on the first close.
#[tauri::command]
pub fn resolve_close(app: AppHandle, decision: String, remember: bool) -> Result<(), String> {
    if decision != "tray" && decision != "quit" {
        return Err(format!("无效的关闭行为: {decision}"));
    }
    if remember {
        let mut settings = config::load();
        settings.close_behavior = decision.clone();
        config::save(&settings)?;
    }
    if decision == "tray" {
        crate::modules::tray::hide_main_window(&app);
    } else {
        app.exit(0);
    }
    Ok(())
}

#[tauri::command]
pub fn get_storage_info() -> Result<StorageInfo, String> {
    let accounts = store::list_accounts()?;
    Ok(StorageInfo {
        data_dir: paths::data_dir()?.to_string_lossy().to_string(),
        codex_home: paths::codex_home().to_string_lossy().to_string(),
        auth_store: config::effective_auth_store(),
        account_count: accounts.len(),
    })
}

#[tauri::command]
pub fn open_data_folder(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = paths::data_dir()?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("打开数据目录失败: {e}"))
}

#[tauri::command]
pub async fn restart_codex() -> Result<(), String> {
    let client = process::Client::resolve(&config::load()).await;
    client.stop().await?;
    client.launch().await
}

#[tauri::command]
pub async fn stop_codex() -> Result<usize, String> {
    process::Client::resolve(&config::load()).await.stop().await
}
