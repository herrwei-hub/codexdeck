//! Codex quota lookup. Calls the official Codex usage endpoint and
//! remaining-percentage calculation (remaining = ceil(100 - used_percent)).

use crate::models::{CodexAccount, CodexQuota, CodexQuotaErrorInfo, SkydiveUsage};
use crate::modules::{oauth, store};
use serde_json::{json, Value};
use std::time::Duration;

const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const ACCOUNTS_CHECK_URL: &str = "https://chatgpt.com/backend-api/accounts/check/v4-2023-04-27";
const ORIGINATOR: &str = "Codex Desktop";

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

fn headers(account: &CodexAccount) -> Result<reqwest::header::HeaderMap, String> {
    let mut map = reqwest::header::HeaderMap::new();
    let token = account.tokens.access_token.trim();
    if token.is_empty() {
        return Err("账号缺少 access_token".to_string());
    }
    map.insert(
        reqwest::header::AUTHORIZATION,
        format!("Bearer {token}")
            .parse()
            .map_err(|e| format!("Authorization 头无效: {e}"))?,
    );
    map.insert(
        "originator",
        ORIGINATOR.parse().map_err(|e| format!("originator 头无效: {e}"))?,
    );
    map.insert(
        reqwest::header::USER_AGENT,
        reqwest::header::HeaderValue::from_str(&format!("{ORIGINATOR}/{}", env!("CARGO_PKG_VERSION")))
            .map_err(|e| e.to_string())?,
    );
    map.insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static("application/json"),
    );
    let workspace_id = oauth::extract_chatgpt_account_id_from_token(token)
        .or_else(|| account.account_id.clone())
        .filter(|s| !s.trim().is_empty());
    if let Some(id) = workspace_id {
        if let Ok(value) = id.parse() {
            map.insert("chatgpt-account-id", value);
        }
    }
    Ok(map)
}

fn remaining_percent(window: Option<&Value>) -> (i32, Option<i64>, Option<i64>) {
    let Some(window) = window else {
        return (100, None, None);
    };
    let used = window
        .get("used_percent")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let remaining = if used.is_finite() && (0.0..=100.0).contains(&used) {
        (100.0 - used).ceil() as i32
    } else {
        0
    };
    let reset_at = window
        .get("reset_at")
        .and_then(|v| v.as_i64())
        .or_else(|| {
            window
                .get("reset_after_seconds")
                .and_then(|v| v.as_i64())
                .filter(|s| *s >= 0)
                .map(|s| crate::models::now_seconds() + s)
        });
    let minutes = window
        .get("limit_window_seconds")
        .and_then(|v| v.as_i64())
        .filter(|s| *s > 0)
        .map(|s| (s + 59) / 60);
    (remaining, reset_at, minutes)
}

fn parse_quota(body: &Value) -> CodexQuota {
    let rate_limit = body.get("rate_limit");
    let primary = rate_limit.and_then(|r| r.get("primary_window"));
    let secondary = rate_limit.and_then(|r| r.get("secondary_window"));
    let (hourly_percentage, hourly_reset_time, hourly_window_minutes) = remaining_percent(primary);
    let (weekly_percentage, weekly_reset_time, weekly_window_minutes) = remaining_percent(secondary);
    CodexQuota {
        skydive: None,
        hourly_percentage,
        hourly_reset_time,
        hourly_window_minutes,
        weekly_percentage,
        weekly_reset_time,
        weekly_window_minutes,
        reset_credits_available: body
            .get("rate_limit_reset_credits")
            .and_then(|v| v.get("available_count"))
            .and_then(|v| v.as_i64()),
    }
}

fn parse_skydive(body: &Value, account_id: &str, email: &str) -> Option<SkydiveUsage> {
    if body.get("account_id")?.as_str()? != account_id
        || !body.get("email")?.as_str()?.eq_ignore_ascii_case(email)
    {
        return None;
    }
    let limit = body.get("rate_limit")?;
    ["primary_window", "secondary_window"].into_iter().filter_map(|key| {
        let window = limit.get(key)?;
        let used = window.get("used_percent")?.as_f64()?;
        if !(0.0..=100.0).contains(&used) {
            return None;
        }
        Some(SkydiveUsage {
            remaining_percent: 100.0 - used,
            is_trial: window["is_trial"].as_bool().unwrap_or(false),
            reset_at: if window["will_reset"] == false { None } else { window["reset_at"].as_i64() },
        })
    }).max_by(|a, b| {
        a.is_trial.cmp(&b.is_trial)
            .then_with(|| b.remaining_percent.total_cmp(&a.remaining_percent))
    })
}

async fn fetch_skydive(account: &CodexAccount) -> Option<SkydiveUsage> {
    let headers = headers(account).ok()?;
    let id = headers.get("chatgpt-account-id")?.to_str().ok()?.to_owned();
    let body = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build().ok()?
        .get(USAGE_URL)
        .query(&[("source", "skydive")])
        .headers(headers)
        .header("OAI-App-Brand", "chatgpt")
        .header("x-openai-codex-pricing-chooser", "1")
        .send().await.ok()?.error_for_status().ok()?
        .json::<Value>().await.ok()?;
    parse_skydive(&body, &id, &account.email)
}

// A background request must not undo a rename, removal or token refresh.
fn latest(account: &CodexAccount) -> Result<CodexAccount, String> {
    store::load_account(&account.id)?
        .filter(|a| a.tokens.access_token == account.tokens.access_token)
        .ok_or_else(|| "账号已变更，已忽略旧的配额结果".to_string())
}

fn quota_error(status: reqwest::StatusCode, body: &Value) -> CodexQuotaErrorInfo {
    let code = body
        .get("detail")
        .and_then(|v| v.get("code"))
        .or_else(|| body.get("error"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    CodexQuotaErrorInfo {
        code,
        message: format!("配额查询失败 (HTTP {status})"),
    }
}

async fn fetch_plan(account: &CodexAccount, http: &reqwest::Client) -> Option<String> {
    let response = http
        .get(ACCOUNTS_CHECK_URL)
        .headers(headers(account).ok()?)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body: Value = response.json().await.ok()?;
    body.pointer("/account/plan_type")
        .or_else(|| body.get("plan_type"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

pub async fn fetch_quota(account: &mut CodexAccount) -> Result<CodexQuota, String> {
    if account.is_api_key_auth() {
        return Err("API Key 账号不提供 ChatGPT 配额".to_string());
    }
    let http = client()?;
    let response = http
        .get(USAGE_URL)
        .headers(headers(account)?)
        .send()
        .await
        .map_err(|e| format!("请求配额失败: {e}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| format!("解析配额响应失败: {e}"))?;
    if !status.is_success() {
        let error = quota_error(status, &body);
        *account = latest(account)?;
        account.quota_error = Some(error.clone());
        account.requires_reauth = Some(matches!(status.as_u16(), 401 | 403));
        let _ = store::upsert_account(account);
        return Err(error.message);
    }
    let mut quota = parse_quota(&body);
    let (plan, skydive) = tokio::join!(fetch_plan(account, &http), fetch_skydive(account));
    quota.skydive = skydive;
    *account = latest(account)?;
    account.quota = Some(quota.clone());
    account.quota_error = None;
    account.requires_reauth = Some(false);
    account.usage_updated_at = Some(crate::models::now_seconds());
    if let Some(plan) = plan {
        account.plan_type = Some(plan);
    }
    store::upsert_account(account)?;
    Ok(quota)
}

pub async fn refresh_all() -> Vec<(String, Result<CodexQuota, String>)> {
    let mut accounts = store::list_accounts().unwrap_or_default();
    let mut results = Vec::new();
    for account in &mut accounts {
        if account.is_api_key_auth() {
            continue;
        }
        results.push((account.id.clone(), fetch_quota(account).await));
    }
    results
}

pub fn empty_quota_placeholder() -> Value {
    json!({ "hourly_percentage": 100, "weekly_percentage": 100 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skydive_is_scoped_and_prefers_trial_then_most_used() {
        let mut body = json!({"account_id":"a","email":"A@example.com","rate_limit":{
            "primary_window":{"used_percent":90},
            "secondary_window":{"used_percent":25.5,"is_trial":true,"reset_at":99,"will_reset":false}
        }});
        let parse = |v: &Value| parse_skydive(v, "a", "a@example.com");
        let trial = parse(&body).unwrap();
        assert_eq!(trial.remaining_percent, 74.5);
        assert!(trial.is_trial && trial.reset_at.is_none());
        assert!(parse_skydive(&body, "b", "a@example.com").is_none());
        assert!(parse_skydive(&body, "a", "other@example.com").is_none());
        body["rate_limit"]["secondary_window"]["is_trial"] = json!(false);
        assert_eq!(parse(&body).unwrap().remaining_percent, 10.0);
        body["rate_limit"] = json!({"primary_window":{"used_percent":101}});
        assert!(parse(&body).is_none());
    }
}
