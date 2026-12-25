//! Codex OAuth (PKCE) login and token refresh.
//! Constants and endpoints follow the official OpenAI Codex OAuth flow.

use crate::models::{CodexAccount, CodexTokens, OAuthStartResult};
use crate::modules::{paths, store};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use uuid::Uuid;

pub const CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
pub const AUTH_ENDPOINT: &str = "https://auth.openai.com/oauth/authorize";
pub const TOKEN_ENDPOINT: &str = "https://auth.openai.com/oauth/token";
pub const SCOPES: &str =
    "openid profile email offline_access api.connectors.read api.connectors.invoke";
pub const ORIGINATOR: &str = "Codex Desktop";
pub const CALLBACK_PORT: u16 = 1455;
pub const FALLBACK_CALLBACK_PORT: u16 = 1457;

static PENDING: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())
}

fn auth_headers(builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    builder
        .header(
            "User-Agent",
            format!(
                "{}/{} ({}; {})",
                ORIGINATOR,
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        )
        .header("originator", ORIGINATOR)
}

fn random_urlsafe(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub fn decode_jwt_payload(token: &str) -> Option<Value> {
    let segment = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(segment)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(segment))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn jwt_expiration(token: &str) -> Option<i64> {
    decode_jwt_payload(token)?
        .get("exp")?
        .as_i64()
}

pub fn email_from_id_token(token: &str) -> Option<String> {
    let claims = decode_jwt_payload(token)?;
    let email = claims
        .get("email")
        .or_else(|| claims.pointer("/profile_data/email"))
        .or_else(|| claims.get("preferred_username"))
        .and_then(|value| value.as_str())?
        .trim();
    if email.is_empty() {
        None
    } else {
        Some(email.to_string())
    }
}

pub fn plan_from_claims(token: &str) -> Option<String> {
    let claims = decode_jwt_payload(token)?;
    claims
        .pointer("/chatgpt_plan_type")
        .or_else(|| claims.get("plan_type"))
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
}

fn auth_claim_string(token: &str, keys: &[&str]) -> Option<String> {
    let claims = decode_jwt_payload(token)?;
    let auth = claims.get("https://api.openai.com/auth")?;
    for key in keys {
        if let Some(value) = auth
            .get(*key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(value.to_string());
        }
    }
    None
}

/// ChatGPT workspace / account ID carried by the live access token.
pub fn extract_chatgpt_account_id_from_token(token: &str) -> Option<String> {
    auth_claim_string(token, &["chatgpt_account_id", "account_id"]).or_else(|| {
        decode_jwt_payload(token)?
            .get("chatgpt_account_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}

pub fn extract_chatgpt_organization_id_from_token(token: &str) -> Option<String> {
    auth_claim_string(
        token,
        &[
            "organization_id",
            "chatgpt_organization_id",
            "chatgpt_org_id",
            "org_id",
            "poid",
            "POID",
        ],
    )
}

/// Derive email / user / plan / workspace identity from the live token pair.
///
/// Codex Desktop requests cloud-config with the `tokens.account_id` written to
/// `~/.codex/auth.json`. If that value is stale (from a different ChatGPT
/// workspace), the desktop client reports that the workspace could not be
/// loaded. Always re-derive it from the token immediately before writing.
pub fn sync_identity_from_tokens(account: &mut CodexAccount) {
    if let Some(email) = email_from_id_token(&account.tokens.id_token)
        .or_else(|| email_from_id_token(&account.tokens.access_token))
    {
        account.email = email;
    }
    if let Some(claims) = decode_jwt_payload(&account.tokens.access_token)
        .or_else(|| decode_jwt_payload(&account.tokens.id_token))
    {
        if let Some(user_id) = claims
            .get("user_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            account.user_id = Some(user_id.to_string());
        }
    }
    if let Some(plan) = plan_from_claims(&account.tokens.id_token)
        .or_else(|| plan_from_claims(&account.tokens.access_token))
    {
        account.plan_type = Some(plan);
    }
    if let Some(account_id) = extract_chatgpt_account_id_from_token(&account.tokens.access_token)
        .or_else(|| extract_chatgpt_account_id_from_token(&account.tokens.id_token))
    {
        account.account_id = Some(account_id);
    }
    if let Some(org_id) = extract_chatgpt_organization_id_from_token(&account.tokens.access_token)
        .or_else(|| extract_chatgpt_organization_id_from_token(&account.tokens.id_token))
    {
        account.organization_id = Some(org_id);
    }
}

pub fn build_account(tokens: CodexTokens) -> Result<CodexAccount, String> {
    let email = email_from_id_token(&tokens.id_token)
        .or_else(|| email_from_id_token(&tokens.access_token))
        .unwrap_or_else(|| format!("codex-{}", &Uuid::new_v4().simple().to_string()[..8]));
    let now = crate::models::now_seconds();
    let mut account = CodexAccount {
        id: Uuid::new_v4().to_string(),
        email,
        auth_mode: crate::models::CodexAuthMode::OAuth,
        openai_api_key: None,
        api_base_url: None,
        account_name: None,
        user_id: None,
        account_id: None,
        organization_id: None,
        plan_type: None,
        subscription_active_until: None,
        tokens,
        token_generation: Some(1),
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
    sync_identity_from_tokens(&mut account);
    Ok(account)
}

pub async fn refresh_tokens(refresh_token: &str) -> Result<CodexTokens, String> {
    let client = http_client()?;
    let response = auth_headers(client.post(TOKEN_ENDPOINT))
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", CLIENT_ID),
            ("refresh_token", refresh_token),
        ])
        .send()
        .await
        .map_err(|e| format!("刷新 Token 请求失败: {e}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| format!("解析 Token 响应失败: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "刷新 Token 失败 ({}): {}",
            status.as_u16(),
            body.get("error_description")
                .or_else(|| body.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error")
        ));
    }
    Ok(CodexTokens {
        id_token: body
            .get("id_token")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        access_token: body
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or("Token 响应缺少 access_token")?
            .to_string(),
        refresh_token: body
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| Some(refresh_token.to_string())),
    })
}

pub async fn exchange_code(code: &str, verifier: &str, redirect_uri: &str) -> Result<CodexTokens, String> {
    let client = http_client()?;
    let response = auth_headers(client.post(TOKEN_ENDPOINT))
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", CLIENT_ID),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .await
        .map_err(|e| format!("交换授权码失败: {e}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| format!("解析授权响应失败: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "OAuth 授权失败 ({}): {}",
            status.as_u16(),
            body.get("error_description")
                .or_else(|| body.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error")
        ));
    }
    Ok(CodexTokens {
        id_token: body
            .get("id_token")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        access_token: body
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or("授权响应缺少 access_token")?
            .to_string(),
        refresh_token: body
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_string),
    })
}

/// Start an OAuth login: opens the browser and waits for the local callback in a
/// background thread. On success the account is saved and `codex:oauth-complete`
/// is emitted through the global AppHandle.
pub fn start_oauth_login(open_browser: impl FnOnce(&str) + Send + 'static) -> Result<OAuthStartResult, String> {
    let listener = TcpListener::bind(("127.0.0.1", CALLBACK_PORT))
        .or_else(|_| TcpListener::bind(("127.0.0.1", FALLBACK_CALLBACK_PORT)))
        .map_err(|e| format!("无法启动 OAuth 本地回调服务 (1455/1457): {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://localhost:{port}/auth/callback");

    let verifier = random_urlsafe(64);
    let challenge = pkce_challenge(&verifier);
    let state = random_urlsafe(24);
    let login_id = Uuid::new_v4().to_string();
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(login_id.clone(), state.clone());

    let auth_url = format!(
        "{AUTH_ENDPOINT}?client_id={CLIENT_ID}&response_type=code&redirect_uri={}&scope={}&code_challenge={challenge}&code_challenge_method=S256&state={state}&originator={ORIGINATOR}",
        url::form_urlencoded::byte_serialize(redirect_uri.as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(SCOPES.as_bytes()).collect::<String>(),
    );

    let login_id_for_thread = login_id.clone();
    std::thread::spawn(move || {
        let result = wait_for_callback_and_complete(
            listener,
            login_id_for_thread.clone(),
            verifier,
            state,
            redirect_uri,
        );
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&login_id_for_thread);
        if let Some(app) = crate::app_handle() {
            use tauri::Emitter;
            let _ = match &result {
                Ok(account) => app.emit("codex:oauth-complete", serde_json::json!({
                    "success": true, "account": account,
                })),
                Err(error) => app.emit("codex:oauth-complete", serde_json::json!({
                    "success": false, "error": error,
                })),
            };
        }
    });

    open_browser(&auth_url);
    Ok(OAuthStartResult { login_id, auth_url })
}

fn wait_for_callback_and_complete(
    listener: TcpListener,
    login_id: String,
    verifier: String,
    expected_state: String,
    redirect_uri: String,
) -> Result<CodexAccount, String> {
    listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    let (mut stream, _) = loop {
        match listener.accept() {
            Ok(pair) => break pair,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() >= deadline {
                    return Err("OAuth 登录超时".to_string());
                }
                if !PENDING
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains_key(&login_id)
                {
                    return Err("OAuth 登录已取消".to_string());
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(error) => return Err(format!("等待 OAuth 回调失败: {error}")),
        }
    };
    let mut buf = [0u8; 8192];
    let size = stream.read(&mut buf).unwrap_or(0);
    let request = String::from_utf8_lossy(&buf[..size]).to_string();
    let first_line = request.lines().next().unwrap_or_default();
    let query = first_line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .split('?')
        .nth(1)
        .unwrap_or_default();
    let params: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    let result = complete_login(&params, &expected_state, &verifier, &redirect_uri);
    let config = crate::modules::config::load();
    let html = result_page(result.is_ok(), &config.language, &config.theme);
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
    result
}

fn complete_login(
    params: &HashMap<String, String>,
    expected_state: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<CodexAccount, String> {
    if params.get("state").map(String::as_str) != Some(expected_state) {
        return Err("OAuth state 校验失败".to_string());
    }
    let code = params.get("code").ok_or("OAuth 回调缺少授权码")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("初始化网络运行时失败: {e}"))?;
    let tokens = runtime.block_on(exchange_code(code, verifier, redirect_uri))?;
    let account = build_account(tokens)?;
    store::upsert_account(&account)?;
    Ok(account)
}

// Only static strings enter the browser. Never include callback parameters or provider errors.
fn result_page(success: bool, language: &str, theme: &str) -> String {
    let english = language == "en";
    let (title, message) = match (english, success) {
        (false, true) => ("授权成功", "账号已保存，请返回 CodexDeck 查看。"),
        (false, false) => ("登录未完成", "请返回 CodexDeck 查看错误提示，然后重新登录。"),
        (true, true) => ("Authorization complete", "Your account is saved. Close this tab and return to CodexDeck."),
        (true, false) => ("Sign-in incomplete", "Return to CodexDeck to check the error and try signing in again."),
    };
    let theme = match theme {
        "dark" => "dark",
        "light" => "light",
        _ => "system",
    };
    include_str!("oauth_result.html")
        .replace("{{lang}}", if english { "en" } else { "zh-CN" })
        .replace("{{theme}}", theme)
        .replace("{{result}}", if success { "success" } else { "error" })
        .replace("{{icon}}", if success { "M4 12l5 5L20 6" } else { "M6 6l12 12M18 6L6 18" })
        .replace("{{title}}", title)
        .replace("{{message}}", message)
        .replace("{{close}}", if english { "Close tab" } else { "关闭此页面" })
        .replace("{{manual}}", if english { "Please close this tab manually." } else { "浏览器未自动关闭，请手动关闭此标签页。" })
        .replace("{{logo}}", include_str!("../../../src/assets/logo.svg"))
}

#[cfg(test)]
mod result_tests {
    use super::*;

    #[test]
    fn renders_localized_outcomes_without_external_assets_or_callback_data() {
        let success = result_page(true, "zh-CN", "light");
        assert!(success.contains("授权成功"));
        assert!(success.contains("data-theme=\"light\""));
        let error = result_page(false, "en", "invalid-theme");
        assert!(error.contains("Sign-in incomplete"));
        assert!(!error.contains("Authorization complete"));
        assert!(!error.contains("invalid-theme"));
        for html in [success, error] {
            assert!(!html.contains("{{"));
            assert!(html.contains("<svg"));
            assert!(!html.contains("src=\"http"));
        }
    }
}

pub fn cancel_oauth_login() {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Import a raw OAuth JSON blob (e.g. an existing `~/.codex/auth.json` or a
/// CodexDeck account JSON export) as a managed account.
pub fn parse_auth_json(content: &str, email_hint: Option<&str>) -> Result<CodexAccount, String> {
    let value: Value = serde_json::from_str(content).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let api_key = value
        .get("OPENAI_API_KEY")
        .or_else(|| value.get("openai_api_key"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(key) = api_key {
        let now = crate::models::now_seconds();
        let email = email_hint
            .map(str::to_string)
            .unwrap_or_else(|| format!("api-key-{}", &Uuid::new_v4().simple().to_string()[..8]));
        return Ok(CodexAccount {
            id: Uuid::new_v4().to_string(),
            email,
            auth_mode: crate::models::CodexAuthMode::Apikey,
            openai_api_key: Some(key.to_string()),
            api_base_url: value
                .get("api_base_url")
                .and_then(|v| v.as_str())
                .map(str::to_string),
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
        });
    }
    let tokens_value = value.get("tokens").unwrap_or(&value);
    let access_token = tokens_value
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or("未找到 access_token 或 OPENAI_API_KEY")?;
    let tokens = CodexTokens {
        id_token: tokens_value
            .get("id_token")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        access_token: access_token.to_string(),
        refresh_token: tokens_value
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_string),
    };
    let mut account = build_account(tokens)?;
    if let Some(email) = email_hint {
        if !email.trim().is_empty() {
            account.email = email.trim().to_string();
        }
    }
    if let Some(plan) = value.get("plan_type").and_then(|v| v.as_str()) {
        account.plan_type = Some(plan.to_string());
    }
    Ok(account)
}

pub fn local_auth_json_path() -> std::path::PathBuf {
    paths::auth_json_path()
}
