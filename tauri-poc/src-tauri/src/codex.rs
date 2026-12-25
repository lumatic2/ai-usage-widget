use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{Failure, WindowSlice};

#[derive(Debug, Clone)]
pub enum CodexError {
    NotConfigured,
    SessionExpired,
    Failed(Failure),
}

fn failed(what: impl Into<String>) -> CodexError {
    CodexError::Failed(Failure::Other(what.into()))
}

const CHATGPT_USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const CODEX_OAUTH_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const CODEX_OAUTH_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";

#[derive(Debug, Clone)]
pub struct CodexUsage {
    pub plan: Option<String>,
    pub account_email: Option<String>,
    pub primary: WindowSlice,
    pub secondary: WindowSlice,
}

#[derive(Deserialize)]
struct AuthTokens {
    access_token: Option<String>,
    account_id: Option<String>,
    refresh_token: Option<String>,
    id_token: Option<String>,
}

#[derive(Deserialize)]
struct AuthFile {
    tokens: Option<AuthTokens>,
    #[serde(rename = "OPENAI_API_KEY")]
    openai_api_key: Option<String>,
}

pub fn default_home() -> PathBuf {
    if let Ok(custom) = std::env::var("CODEX_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    crate::home_dir().join(".codex")
}

fn load_auth(home: &Path) -> Result<AuthFile, CodexError> {
    let path = home.join("auth.json");
    if !path.exists() {
        return Err(CodexError::NotConfigured);
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| failed(format!("auth.json: {e}")))?;
    serde_json::from_str(&raw).map_err(|e| failed(format!("auth.json: {e}")))
}

/// (account id, access token) signed in at `home`; the id survives token
/// refreshes and changes on an account switch.
pub fn identity(home: &Path) -> Option<(String, String)> {
    let tokens = load_auth(home).ok()?.tokens?;
    Some((
        tokens.account_id.unwrap_or_default(),
        tokens.access_token.unwrap_or_default(),
    ))
}

/// Extract the signed-in account email from the OpenAI id_token JWT payload.
/// Decoded locally only — the token itself never leaves the machine for this.
pub fn email_from_id_token(id_token: &str) -> Option<String> {
    use base64::Engine;
    let payload = id_token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim())
        .ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    claims
        .get("email")
        .and_then(|e| e.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_window(v: &serde_json::Value) -> WindowSlice {
    WindowSlice {
        used_percent: v.get("used_percent").and_then(|x| x.as_f64()),
        reset_after_seconds: v.get("reset_after_seconds").and_then(|x| x.as_i64()),
    }
}

/// (5-hour, weekly). Plans without a 5-hour limit report the weekly window as
/// `primary_window`, so the length decides which one it is, not the position.
fn parse_windows(rate_limit: Option<&serde_json::Value>) -> (WindowSlice, WindowSlice) {
    let mut session = WindowSlice::default();
    let mut weekly = WindowSlice::default();
    for (key, is_weekly_by_position) in [("primary_window", false), ("secondary_window", true)] {
        let Some(window) = rate_limit.and_then(|r| r.get(key)).filter(|w| w.is_object()) else {
            continue;
        };
        let is_weekly = window
            .get("limit_window_seconds")
            .and_then(|x| x.as_i64())
            .map_or(is_weekly_by_position, |seconds| seconds > 24 * 3600);
        *(if is_weekly { &mut weekly } else { &mut session }) = parse_window(window);
    }
    (session, weekly)
}

pub async fn fetch_usage(
    home: &Path,
    timeout_ms: u64,
    max_retries: u32,
) -> Result<CodexUsage, CodexError> {
    let auth = load_auth(home)?;
    let tokens = auth.tokens.unwrap_or(AuthTokens {
        access_token: None,
        account_id: None,
        refresh_token: None,
        id_token: None,
    });
    let account_email = tokens.id_token.as_deref().and_then(email_from_id_token);
    let access_token = tokens
        .access_token
        .or(auth.openai_api_key)
        .ok_or(CodexError::NotConfigured)?;
    let account_id = tokens.account_id.unwrap_or_default();
    let refresh_token = tokens.refresh_token.unwrap_or_default();

    let body = send_with_retries(
        CHATGPT_USAGE_URL,
        home,
        &access_token,
        &account_id,
        &refresh_token,
        Duration::from_millis(timeout_ms.max(2000)),
        max_retries,
    )
    .await?;

    let plan = body.get("plan_type").and_then(|x| x.as_str()).map(plan_name);
    let (primary, secondary) = parse_windows(body.get("rate_limit"));

    Ok(CodexUsage {
        plan,
        account_email,
        primary,
        secondary,
    })
}

/// What OpenAI calls a plan. Its server has names of its own: "pro" is the middle one of
/// three. The list is the Codex CLI's (codex-rs/tui/src/subscription.rs).
fn plan_name(id: &str) -> String {
    let name = match id {
        "free" => "Free",
        "go" => "Go",
        "plus" => "Plus",
        "prolite" => "Pro 100",
        "pro" => "Pro 200",
        "promax" => "Pro 500",
        "team" | "self_serve_business_usage_based" => "Business",
        "self_serve_business_prolite" => "Business Premium",
        "business" | "enterprise" | "hc" | "ent26" | "enterprise_cbp_usage_based"
        | "enterprise_cbp_automation" | "hc_consumption" | "law" | "finserv" => "Enterprise",
        "edu" | "education" => "Edu",
        "edu_plus" => "Edu Plus",
        "edu_pro" => "Edu Pro",
        "sci" => "Academic Researchers",
        "sci_plus" => "Academic Researchers Plus",
        _ => return id.replace('_', " "),
    };
    name.into()
}

async fn send_with_retries(
    url: &str,
    home: &Path,
    access_token: &str,
    account_id: &str,
    refresh_token: &str,
    timeout: Duration,
    max_retries: u32,
) -> Result<serde_json::Value, CodexError> {
    let mut token = access_token.to_string();
    let mut renewed = false;
    let mut attempt = 0;
    loop {
        let mut req = crate::http_client()
            .get(url)
            .timeout(timeout)
            .header("Accept", "application/json")
            .header("Authorization", format!("Bearer {token}"))
            .header("User-Agent", crate::USER_AGENT);
        if !account_id.is_empty() {
            req = req.header("ChatGPT-Account-Id", account_id);
        }

        let (retryable, failure) = match req.send().await {
            Ok(resp) => {
                let code = resp.status().as_u16();
                if code == 401 && !renewed && !refresh_token.is_empty() {
                    renewed = true;
                    token = renew_token(home, &token, refresh_token, timeout).await?;
                    continue;
                }
                if code == 401 || code == 403 {
                    return Err(CodexError::SessionExpired);
                }
                if resp.status().is_success() {
                    return resp
                        .json::<serde_json::Value>()
                        .await
                        .map_err(|e| failed(format!("Codex usage: {e}")));
                }
                (code >= 500, Failure::Status(code))
            }
            Err(e) => {
                (e.is_timeout() || e.is_connect() || e.is_request() || e.is_body(), e.into())
            }
        };
        if !retryable || attempt >= max_retries {
            return Err(CodexError::Failed(failure));
        }
        sleep_backoff(attempt).await;
        attempt += 1;
    }
}

async fn sleep_backoff(attempt: u32) {
    let ms = 400u64 * u64::from(attempt + 1);
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

#[derive(Deserialize)]
struct RefreshResponse {
    access_token: Option<String>,
    id_token: Option<String>,
    refresh_token: Option<String>,
}

async fn renew_token(
    home: &Path,
    rejected_token: &str,
    refresh_token: &str,
    timeout: Duration,
) -> Result<String, CodexError> {
    // Codex may have renewed the login meanwhile. Refresh tokens are single-use,
    // so spending ours again would sign the CLI out.
    if let Some((_, current)) = identity(home) {
        if !current.is_empty() && current != rejected_token {
            return Ok(current);
        }
    }
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", CODEX_OAUTH_CLIENT_ID),
    ];
    let resp = crate::http_client()
        .post(CODEX_OAUTH_TOKEN_URL)
        .timeout(timeout)
        .header("Accept", "application/json")
        .header("User-Agent", crate::USER_AGENT)
        .form(&form)
        .send()
        .await
        .map_err(|e| CodexError::Failed(e.into()))?;
    match resp.status().as_u16() {
        200..=299 => {}
        400 | 401 | 403 => return Err(CodexError::SessionExpired),
        code => return Err(CodexError::Failed(Failure::Status(code))),
    }
    let body: RefreshResponse = resp
        .json()
        .await
        .map_err(|e| failed(format!("token refresh: {e}")))?;
    let new_access = body
        .access_token
        .clone()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("token refresh: no access_token"))?;
    let _ = persist_tokens(&home.join("auth.json"), refresh_token, body);
    Ok(new_access)
}

/// Write renewed tokens back, preserving unknown fields. Skipped when the file
/// no longer holds the refresh token we spent (another account signed in).
fn persist_tokens(path: &Path, spent_refresh_token: &str, new: RefreshResponse) -> Option<()> {
    let raw = std::fs::read_to_string(path).ok()?;
    let mut auth: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let tokens = auth.get_mut("tokens")?.as_object_mut()?;
    if tokens.get("refresh_token")?.as_str()? != spent_refresh_token {
        return None;
    }
    for (key, value) in [
        ("access_token", new.access_token),
        ("id_token", new.id_token),
        ("refresh_token", new.refresh_token),
    ] {
        if let Some(value) = value.filter(|s| !s.is_empty()) {
            tokens.insert(key.into(), value.into());
        }
    }
    auth.as_object_mut()?
        .insert("last_refresh".into(), chrono::Utc::now().to_rfc3339().into());
    std::fs::write(path, serde_json::to_string_pretty(&auth).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    fn fake_jwt(payload: &str) -> String {
        let b64 = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s);
        format!("{}.{}.{}", b64("{\"alg\":\"RS256\"}"), b64(payload), b64("sig"))
    }

    #[test]
    fn answers_of_the_server() {
        let ask_within = |ms, url: &str| {
            let timeout = Duration::from_millis(ms);
            let call = send_with_retries(url, Path::new(""), "token", "", "", timeout, 1);
            tauri::async_runtime::block_on(call)
        };
        let ask = |answers| ask_within(30_000, &crate::tests::serve(answers));
        const DOWN: (&str, &str) = ("503 Service Unavailable", "");
        assert!(ask(&[DOWN, ("200 OK", "{}")]).is_ok());
        assert!(matches!(ask(&[DOWN, DOWN]), Err(CodexError::Failed(Failure::Status(503)))));
        let silent = ask_within(200, &crate::tests::serve(&[("", "")]));
        assert!(matches!(silent, Err(CodexError::Failed(Failure::TimedOut))));
        let nowhere = ask_within(30_000, "http://127.0.0.1:0/");
        assert!(matches!(nowhere, Err(CodexError::Failed(Failure::Offline))));
        assert!(matches!(ask(&[("200 OK", "<html>")]), Err(CodexError::Failed(Failure::Other(_)))));
        // Without a refresh token there is nothing to renew the login with.
        assert!(matches!(ask(&[("401 Unauthorized", "{}")]), Err(CodexError::SessionExpired)));
    }

    #[test]
    fn extracts_email_from_jwt_payload() {
        let token = fake_jwt("{\"email\":\"user@example.com\",\"sub\":\"x\"}");
        assert_eq!(
            email_from_id_token(&token),
            Some("user@example.com".to_string())
        );
    }

    #[test]
    fn missing_or_empty_email_yields_none() {
        assert_eq!(email_from_id_token(&fake_jwt("{\"sub\":\"x\"}")), None);
        assert_eq!(email_from_id_token(&fake_jwt("{\"email\":\"  \"}")), None);
        assert_eq!(email_from_id_token("not-a-jwt"), None);
    }

    #[test]
    fn plans_have_the_names_on_the_price_list() {
        let names = ["prolite", "pro", "promax", "team", "business", "next_plan"].map(plan_name);
        assert_eq!(names, ["Pro 100", "Pro 200", "Pro 500", "Business", "Enterprise", "next plan"]);
    }

    fn used(window: &WindowSlice) -> Option<f64> {
        window.used_percent
    }

    #[test]
    fn weekly_only_plan_is_not_shown_as_five_hour() {
        // Pro response as of 2026-12: weekly limit in the primary slot.
        let (session, weekly) = parse_windows(Some(&serde_json::json!({
            "primary_window": { "used_percent": 39, "limit_window_seconds": 604800,
                                "reset_after_seconds": 537782 },
            "secondary_window": null
        })));
        assert_eq!((used(&session), used(&weekly)), (None, Some(39.0)));
        assert_eq!(weekly.reset_after_seconds, Some(537782));
    }

    #[test]
    fn both_windows_and_missing_lengths() {
        let (session, weekly) = parse_windows(Some(&serde_json::json!({
            "primary_window": { "used_percent": 7, "limit_window_seconds": 18000 },
            "secondary_window": { "used_percent": 1, "limit_window_seconds": 604800 }
        })));
        assert_eq!((used(&session), used(&weekly)), (Some(7.0), Some(1.0)));

        let (session, weekly) = parse_windows(Some(&serde_json::json!({
            "primary_window": { "used_percent": 7 }, "secondary_window": { "used_percent": 1 }
        })));
        assert_eq!((used(&session), used(&weekly)), (Some(7.0), Some(1.0)));

        let (session, weekly) = parse_windows(None);
        assert_eq!((used(&session), used(&weekly)), (None, None));
    }

    #[test]
    fn renewed_tokens_never_overwrite_another_login() {
        let path = std::env::temp_dir().join(format!("codex-auth-{}.json", std::process::id()));
        let renewed = || RefreshResponse {
            access_token: Some("new".into()),
            id_token: None,
            refresh_token: Some("r2".into()),
        };
        std::fs::write(&path, r#"{"auth_mode":"chatgpt","tokens":{"access_token":"old","refresh_token":"r1"}}"#).unwrap();
        assert!(persist_tokens(&path, "other", renewed()).is_none());
        assert!(std::fs::read_to_string(&path).unwrap().contains("old"));
        assert!(persist_tokens(&path, "r1", renewed()).is_some());
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["auth_mode"], "chatgpt");
        assert_eq!(saved["tokens"]["access_token"], "new");
        assert_eq!(saved["tokens"]["refresh_token"], "r2");
        std::fs::remove_file(&path).unwrap();
    }
}
