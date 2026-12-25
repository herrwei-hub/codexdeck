//! Serialized Codex account switch transaction with step-by-step progress.
//! Credential preparation always completes before stopping the running client
//! or replacing the official credential store.

use crate::models::{CodexAccount, SwitchProgress};
use crate::modules::{auth, config, oauth, process, store};
use serde_json::{json, Value};
use std::sync::LazyLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static SWITCH_LOCK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

fn emit(
    app: &AppHandle,
    account_id: &str,
    status: &str,
    progress: i32,
    step: Option<&str>,
    step_status: Option<&str>,
    details: Option<Value>,
    launch_mode: Option<String>,
    error: Option<String>,
) {
    let _ = app.emit(
        "codex:switch-progress",
        SwitchProgress {
            account_id: account_id.to_string(),
            stage: step.unwrap_or(status).to_string(),
            status: status.to_string(),
            progress,
            error,
            step: step.map(str::to_string),
            step_status: step_status.map(str::to_string),
            details,
            launch_mode,
        },
    );
}

fn emit_step(
    app: &AppHandle,
    account_id: &str,
    step: &str,
    step_status: &str,
    progress: i32,
    details: Value,
    launch_mode: Option<&str>,
) {
    emit(
        app,
        account_id,
        "running",
        progress,
        Some(step),
        Some(step_status),
        Some(details),
        launch_mode.map(str::to_string),
        None,
    );
}

fn fail(
    app: &AppHandle,
    account_id: &str,
    step: &str,
    progress: i32,
    message: String,
) -> String {
    emit(
        app,
        account_id,
        "error",
        progress,
        Some(step),
        Some("error"),
        Some(json!({ "error": message })),
        None,
        Some(message.clone()),
    );
    message
}

/// Small pause so the step view renders each stage in order instead of flashing
/// straight to 100% when everything is cached.
async fn beat() {
    tokio::time::sleep(Duration::from_millis(130)).await;
}

pub async fn switch_account(
    app: &AppHandle,
    account_id: &str,
    launch_after_switch: Option<bool>,
) -> Result<CodexAccount, String> {
    let _guard = SWITCH_LOCK.lock().await;
    let mut account = store::load_account(account_id)?
        .ok_or_else(|| format!("账号不存在: {account_id}"))?;
    let settings = config::load();
    let launch_mode = settings.launch_mode.clone();
    let launch_on_switch = launch_after_switch.unwrap_or(settings.launch_on_switch);
    let account_kind = if account.is_api_key_auth() { "apikey" } else { "oauth" };
    let codex_home = crate::modules::paths::codex_home().to_string_lossy().to_string();
    let base_details = json!({
        "accountKind": account_kind,
        "codexHome": codex_home,
        "email": account.email,
    });

    emit_step(
        app,
        account_id,
        "credentials",
        "running",
        6,
        base_details.clone(),
        Some(&launch_mode),
    );
    beat().await;

    // 1. Re-derive identity from the live token pair before anything is written.
    //    This keeps `tokens.account_id` aligned with Codex Desktop's cloud-config
    //    expectation so switching does not produce a "workspace cannot be loaded".
    if !account.is_api_key_auth() {
        oauth::sync_identity_from_tokens(&mut account);
    }
    emit_step(
        app,
        account_id,
        "credentials",
        "completed",
        16,
        base_details.clone(),
        Some(&launch_mode),
    );
    beat().await;

    // 2. Check access token validity before touching the running client.
    emit_step(app, account_id, "accessToken", "running", 22, json!({}), Some(&launch_mode));
    let expired = !account.is_api_key_auth()
        && (account.tokens.access_token.trim().is_empty()
            || oauth::jwt_expiration(&account.tokens.access_token)
                .is_some_and(|exp| exp <= crate::models::now_seconds() + 300));
    let expires_at = oauth::jwt_expiration(&account.tokens.access_token);
    emit_step(
        app,
        account_id,
        "accessToken",
        "completed",
        30,
        json!({
            "refreshDue": expired,
            "expiresAt": expires_at,
            "email": account.email,
        }),
        Some(&launch_mode),
    );
    beat().await;

    // 3. Refresh tokens if needed; failures leave the running client untouched.
    if expired {
        emit_step(
            app,
            account_id,
            "refreshTokens",
            "running",
            36,
            json!({ "required": true }),
            Some(&launch_mode),
        );
        let refresh_token = account
            .tokens
            .refresh_token
            .clone()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                fail(
                    app,
                    account_id,
                    "refreshTokens",
                    36,
                    "CODEX_SWITCH_AUTH_REQUIRED: Token 已过期，请重新授权".to_string(),
                )
            })?;
        let tokens = oauth::refresh_tokens(&refresh_token)
            .await
            .map_err(|e| {
                fail(
                    app,
                    account_id,
                    "refreshTokens",
                    36,
                    format!("CODEX_SWITCH_AUTH_REQUIRED: {e}"),
                )
            })?;
        account.tokens = tokens;
        account.token_updated_at = Some(crate::models::now_seconds());
        account.token_generation = Some(account.token_generation.unwrap_or(0) + 1);
        account.requires_reauth = Some(false);
        account.authorization_status = None;
        oauth::sync_identity_from_tokens(&mut account);
        store::upsert_account(&account)?;
        emit_step(
            app,
            account_id,
            "refreshTokens",
            "completed",
            46,
            json!({ "tokenGenerationChanged": true }),
            Some(&launch_mode),
        );
    } else {
        emit_step(
            app,
            account_id,
            "refreshTokens",
            "skipped",
            46,
            json!({ "required": false }),
            Some(&launch_mode),
        );
    }
    beat().await;

    // 4. Stop the running official Codex client before replacing credentials.
    emit_step(app, account_id, "stopRuntime", "running", 52, json!({}), Some(&launch_mode));
    let client = process::Client::resolve(&settings).await;
    let stopped = client.stop()
        .await
        .map_err(|e| fail(app, account_id, "stopRuntime", 52, e))?;
    emit_step(
        app,
        account_id,
        "stopRuntime",
        "completed",
        62,
        json!({ "stopped": stopped }),
        Some(&launch_mode),
    );
    beat().await;

    // 5. Write credentials into the official store.
    emit_step(app, account_id, "writeCredentials", "running", 68, json!({}), Some(&launch_mode));
    let mode = config::effective_auth_store();
    let written_mode = auth::write_credentials(&account, &mode).map_err(|e| {
        fail(app, account_id, "writeCredentials", 68, e)
    })?;
    emit_step(
        app,
        account_id,
        "writeCredentials",
        "completed",
        78,
        json!({ "store": written_mode, "codexHome": codex_home }),
        Some(&launch_mode),
    );
    beat().await;

    // 6. Sync config.toml and the local account index.
    emit_step(app, account_id, "syncSettings", "running", 82, json!({}), Some(&launch_mode));
    auth::sync_config_toml(&account)?;
    store::set_current_account_id(account_id)?;
    account.touch_switch();
    store::upsert_account(&account)?;
    emit_step(
        app,
        account_id,
        "syncSettings",
        "completed",
        88,
        json!({ "authStore": config::effective_auth_store() }),
        Some(&launch_mode),
    );
    beat().await;

    // 7. Optionally relaunch the selected official client.
    if launch_on_switch {
        emit_step(app, account_id, "startClient", "running", 92, json!({ "launchMode": launch_mode }), Some(&launch_mode));
        match client.launch().await {
            Ok(()) => emit_step(
                app,
                account_id,
                "startClient",
                "completed",
                98,
                json!({ "launchMode": launch_mode }),
                Some(&launch_mode),
            ),
            Err(error) => {
                // The switch is committed. Keep the launch error visible and update the active account.
                fail(app, account_id, "startClient", 98, format!("账号已切换。{error}"));
                return Ok(account);
            }
        }
    } else {
        emit_step(
            app,
            account_id,
            "startClient",
            "skipped",
            98,
            json!({ "launchMode": launch_mode }),
            Some(&launch_mode),
        );
    }

    emit(app, account_id, "completed", 100, None, None, None, Some(launch_mode), None);
    Ok(account)
}
