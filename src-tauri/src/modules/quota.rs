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

#[derive(Default)]
struct Subscription {
    plan: Option<String>,
    until: Option<chrono::DateTime<chrono::Utc>>,
}

fn expiry(value: &Value) -> Option<chrono::DateTime<chrono::Utc>> {
    let raw = value.as_str().map(str::trim);
    if let Some(n) = value.as_i64().or_else(|| raw?.parse::<i64>().ok()) {
        if n <= 0 {
            return None;
        }
        return chrono::DateTime::from_timestamp_millis(if n < 1_000_000_000_000 { n * 1000 } else { n });
    }
    let text = raw?;
    chrono::DateTime::parse_from_rfc3339(text).ok().map(|d| d.to_utc())
        .or_else(|| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0).map(|d| d.and_utc()))
}

fn workspace_id(record: &Value) -> Option<&str> {
    let account = record.get("account").unwrap_or(record);
    ["account_id", "id", "chatgpt_account_id", "workspace_id"].iter()
        .find_map(|key| account.get(*key)?.as_str().filter(|v| !v.is_empty()))
}

fn subscription(record: &Value) -> Subscription {
    let account = record.get("account").unwrap_or(record);
    let entitlement = &record["entitlement"];
    let until = expiry(&entitlement["expires_at"])
        .or_else(|| expiry(&account["active_until"]))
        .or_else(|| expiry(&account["expires_at"]));
    let plan = ["plan_type", "planType", "subscription_plan"].iter()
        .find_map(|key| account.get(*key)?.as_str());
    let paid = entitlement["subscription_plan"].as_str();
    let plan = if plan.is_some_and(|p| p.eq_ignore_ascii_case("free"))
        && !until.is_some_and(|end| end > chrono::Utc::now()) {
        plan
    } else {
        paid.or(plan)
    };
    Subscription { plan: plan.map(str::to_owned), until }
}

fn account_subscription(body: &Value, id: Option<&str>) -> Option<Subscription> {
    // Never borrow the default workspace's subscription for a different account.
    let record = match body.get("accounts").unwrap_or(body) {
        Value::Array(items) => items.iter().find(|item| id.is_some() && workspace_id(item) == id)?,
        Value::Object(items) if body.get("accounts").is_some() => {
            let expected = id?;
            items.iter().find(|(key, item)| {
                workspace_id(item).unwrap_or(key.as_str()) == expected
            })?.1
        }
        _ if id.is_some() && workspace_id(body).is_some() && workspace_id(body) != id => return None,
        _ => body,
    };
    Some(subscription(record))
}

async fn fetch_subscription(account: &CodexAccount, http: &reqwest::Client) -> Option<Subscription> {
    let auth = headers(account).ok()?;
    let id = auth.get("chatgpt-account-id").and_then(|v| v.to_str().ok());
    let check = async {
        let data = http.get(ACCOUNTS_CHECK_URL)
            .headers(auth.clone())
            .send().await.ok()?.error_for_status().ok()?.json::<Value>().await.ok()?;
        account_subscription(&data, id)
    }.await;
    let mut snapshot = check.unwrap_or_default();
    let free = snapshot.plan.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("free"));
    if let Some(id) = id.filter(|_| !free) {
        let details = async {
            let data = http.get("https://chatgpt.com/backend-api/subscriptions")
                .query(&[("account_id", id)])
                .headers(auth.clone())
                .timeout(Duration::from_secs(8))
                .send().await.ok()?.error_for_status().ok()?.json::<Value>().await.ok()?;
            if data["account_id"].as_str().is_some_and(|actual| actual != id) {
                return None;
            }
            Some(subscription(&data))
        }.await;
        if let Some(extra) = details {
            // The subscription can lag behind a renewed entitlement.
            let now = chrono::Utc::now();
            if let Some(end) = extra.until {
                if end > now || !snapshot.until.is_some_and(|date| date > now) {
                    snapshot.until = Some(end);
                }
            }
            snapshot.plan = snapshot.plan.or(extra.plan);
        }
    }
    Some(snapshot)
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
    let (snapshot, skydive) = tokio::join!(fetch_subscription(account, &http), fetch_skydive(account));
    quota.skydive = skydive;
    *account = latest(account)?;
    account.quota = Some(quota.clone());
    account.quota_error = None;
    account.requires_reauth = Some(false);
    account.usage_updated_at = Some(crate::models::now_seconds());
    if let Some(snapshot) = snapshot {
        if let Some(plan) = snapshot.plan {
            account.plan_type = Some(plan);
        }
        if account.plan_type.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("free")) {
            account.subscription_active_until = None;
        } else if let Some(end) = snapshot.until {
            account.subscription_active_until = Some(end.to_rfc3339());
        }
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
    fn subscription_matches_workspace_and_normalizes_dates() {
        let body = json!({"accounts":{
            "default":{"account":{"id":"other","plan_type":"free"}},
            "mine":{"entitlement":{"expires_at":"2035-01-01T00:00:00Z","subscription_plan":"plus"}}
        }});
        let result = account_subscription(&body, Some("mine")).unwrap();
        assert_eq!(result.plan.as_deref(), Some("plus"));
        assert_eq!(result.until, expiry(&json!(2051222400_i64)));
        assert!(account_subscription(&body, Some("unknown")).is_none());
        let list = json!({"accounts":[{"account":{"account_id":"mine","expires_at":2051222400000_i64}}]});
        assert_eq!(account_subscription(&list, Some("mine")).unwrap().until, result.until);
        assert_eq!(subscription(&json!({"active_until":"2035-01-01"})).until, result.until);
        assert!(expiry(&json!("invalid")).is_none());
    }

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
