use chrono::DateTime;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::orca::ClaudeAccount;
use crate::{Failure, WindowSlice};

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const OAUTH_BETA: &str = "oauth-2025-04-20";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClaudeUsage {
    pub primary: WindowSlice,
    pub secondary: WindowSlice,
    pub scoped: Vec<ScopedWindow>,
}

impl ClaudeUsage {
    /// See [`WindowSlice::aged`].
    pub fn aged(&self, elapsed: Duration) -> ClaudeUsage {
        let scoped = self.scoped.iter().map(|scoped| ScopedWindow {
            label: scoped.label.clone(),
            window: scoped.window.aged(elapsed),
        });
        ClaudeUsage {
            primary: self.primary.aged(elapsed),
            secondary: self.secondary.aged(elapsed),
            scoped: scoped.collect(),
        }
    }

    /// How many limits have a percentage.
    pub fn known_limits(&self) -> usize {
        let scoped = self.scoped.iter().map(|scoped| &scoped.window);
        [&self.primary, &self.secondary]
            .into_iter()
            .chain(scoped)
            .filter(|window| window.used_percent.is_some())
            .count()
    }
}

/// Model-scoped usage window (e.g. the Fable-only weekly limit) from the
/// `limits` array of the OAuth usage response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopedWindow {
    pub label: String,
    #[serde(flatten)]
    pub window: WindowSlice,
}

#[derive(Debug)]
pub enum ClaudeError {
    NotConfigured,
    SessionExpired,
    /// Refused with 429; the server asked to wait this long (0 if it didn't say).
    RateLimited(Duration),
    Failed(Failure),
}

impl ClaudeError {
    /// `None`: it is about the login.
    pub fn failure(&self) -> Option<Failure> {
        match self {
            ClaudeError::NotConfigured | ClaudeError::SessionExpired => None,
            ClaudeError::RateLimited(wait) => Some(Failure::RateLimited(wait.as_secs().div_ceil(60))),
            ClaudeError::Failed(failure) => Some(failure.clone()),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OauthBlock {
    access_token: Option<String>,
    subscription_type: Option<String>,
    organization_uuid: Option<String>,
    account_uuid: Option<String>,
    expires_at: Option<i64>,
}

#[derive(Deserialize)]
struct CredentialsFile {
    #[serde(rename = "claudeAiOauth")]
    claude_ai_oauth: Option<OauthBlock>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OauthAccount {
    email_address: Option<String>,
    organization_uuid: Option<String>,
    /// As Anthropic writes it. Older versions of Claude Code don't save it.
    plan_display_name: Option<String>,
    organization_rate_limit_tier: Option<String>,
}

#[derive(Deserialize)]
struct ClaudeJson {
    #[serde(rename = "oauthAccount")]
    oauth_account: Option<OauthAccount>,
}

/// A Claude Code login: the token plus whose it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub access_token: String,
    subscription_type: Option<String>,
    organization_uuid: Option<String>,
    account_uuid: Option<String>,
    expires_at: i64,
    email: Option<String>,
    /// The `.claude.json` naming the account when `email` isn't known.
    account_info: PathBuf,
}

fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl Login {
    fn read(config_dir: &Path, account_info: PathBuf) -> Option<Login> {
        let raw = std::fs::read_to_string(config_dir.join(".credentials.json")).ok()?;
        let oauth = serde_json::from_str::<CredentialsFile>(&raw).ok()?.claude_ai_oauth?;
        Some(Login {
            access_token: non_empty(oauth.access_token)?,
            subscription_type: non_empty(oauth.subscription_type),
            organization_uuid: non_empty(oauth.organization_uuid),
            account_uuid: non_empty(oauth.account_uuid),
            expires_at: oauth.expires_at.unwrap_or(i64::MAX),
            email: None,
            account_info,
        })
    }

    fn account(&self) -> Option<OauthAccount> {
        let raw = std::fs::read_to_string(&self.account_info).ok()?;
        serde_json::from_str::<ClaudeJson>(&raw).ok()?.oauth_account
    }

    fn email(&self) -> Option<String> {
        self.email.clone().or_else(|| non_empty(self.account()?.email_address))
    }

    /// The plan by its current name. The login itself says "max" for Max and Ultra alike.
    fn plan(&self) -> Option<String> {
        let account = self.account().filter(|account| {
            self.organization_uuid.is_none() || account.organization_uuid == self.organization_uuid
        });
        let name = account.and_then(|account| {
            let is_ultra = account.organization_rate_limit_tier.as_deref() == Some("default_claude_max_20x");
            non_empty(account.plan_display_name).or_else(|| is_ultra.then(|| "Ultra".into()))
        });
        name.or_else(|| self.subscription_type.as_deref().map(capitalized))
    }

    /// Email and plan, as shown on the panel.
    pub fn label(&self) -> Option<String> {
        self.email().map(|email| match self.plan() {
            Some(plan) => format!("{email} · {plan}"),
            None => email,
        })
    }

    /// Stable identity of the account: survives token refreshes, changes on a
    /// switch. `.claude.json` is only parsed for logins without an account UUID.
    pub fn account_key(&self) -> String {
        let person = self.account_uuid.clone().or_else(|| self.email());
        account_key(self.organization_uuid.as_deref(), person.as_deref())
    }

    /// The organization is this one account. In a team, members have limits of
    /// their own.
    fn is_personal(&self) -> bool {
        matches!(self.subscription_type.as_deref(), Some("pro" | "max"))
    }

    fn is_expired(&self) -> bool {
        self.expires_at <= chrono::Utc::now().timestamp_millis()
    }
}

pub fn account_key(organization: Option<&str>, person: Option<&str>) -> String {
    format!("{}/{}", organization.unwrap_or_default(), person.unwrap_or_default())
}

/// The login behind the Orca-selected account, or Claude Code's own login when
/// Orca selects none.
pub fn resolve_login(selected: Option<&ClaudeAccount>) -> Option<Login> {
    resolve_login_in(&crate::home_dir(), selected)
}

fn resolve_login_in(user_dir: &Path, selected: Option<&ClaudeAccount>) -> Option<Login> {
    let default = Login::read(&user_dir.join(".claude"), user_dir.join(".claude.json"));
    let Some(account) = selected else {
        return default;
    };
    // Orca can run an account straight from ~/.claude, leaving no token in the
    // managed home — accept the default login only if it is that same account.
    let default = default.filter(|login| {
        login.organization_uuid.is_some()
            && login.organization_uuid == account.organization_uuid
            && (login.is_personal()
                || login.email().zip(account.email.as_ref()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)))
    });
    let managed = Login::read(&account.home, account.home.join(".claude.json"));
    let mut login = managed.into_iter().chain(default).max_by_key(|l| l.expires_at)?;
    if login.organization_uuid.is_none() {
        login.organization_uuid = account.organization_uuid.clone();
    }
    if login.organization_uuid == account.organization_uuid {
        login.email = account.email.clone();
    }
    Some(login)
}

fn request_timeout(timeout_ms: u64) -> Duration {
    Duration::from_millis(timeout_ms.max(15_000))
}

fn seconds_until_rfc3339(s: &str) -> Option<i64> {
    let dt = DateTime::parse_from_rfc3339(s).ok()?;
    let now = chrono::Utc::now().timestamp();
    Some((dt.timestamp() - now).max(0))
}

fn parse_window(payload: Option<&serde_json::Value>) -> WindowSlice {
    let Some(obj) = payload.and_then(|v| v.as_object()) else {
        return WindowSlice {
            used_percent: None,
            reset_after_seconds: None,
        };
    };
    let used_percent = obj
        .get("utilization")
        .and_then(|v| v.as_f64())
        .map(|n| n.round().clamp(0.0, 100.0));
    let reset_after_seconds = obj
        .get("resets_at")
        .and_then(|v| v.as_str())
        .and_then(seconds_until_rfc3339);
    WindowSlice {
        used_percent,
        reset_after_seconds,
    }
}

/// Pull model-scoped windows (e.g. the Fable weekly limit) out of the OAuth
/// usage response's `limits` array. Unscoped entries (`session`, `weekly_all`)
/// duplicate `five_hour`/`seven_day` and are skipped.
fn parse_scoped_windows(payload: &serde_json::Value) -> Vec<ScopedWindow> {
    let Some(limits) = payload.get("limits").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    limits
        .iter()
        .filter_map(|limit| {
            let label = limit
                .get("scope")?
                .get("model")?
                .get("display_name")?
                .as_str()?
                .trim()
                .to_string();
            if label.is_empty() {
                return None;
            }
            let used_percent = limit
                .get("percent")
                .and_then(|v| v.as_f64())
                .map(|n| n.round().clamp(0.0, 100.0));
            let reset_after_seconds = limit
                .get("resets_at")
                .and_then(|v| v.as_str())
                .and_then(seconds_until_rfc3339);
            Some(ScopedWindow {
                label,
                window: WindowSlice { used_percent, reset_after_seconds },
            })
        })
        .collect()
}

/// Whether the answer means that the login is no longer accepted. Cloudflare turns
/// programs away with a 403, too, but with a web page: that says nothing about it.
fn is_login_rejected(status: u16, payload: Option<&serde_json::Value>) -> bool {
    status == 401 || payload.is_some_and(|p| status == 403 || detect_permission_error(p))
}

fn detect_permission_error(payload: &serde_json::Value) -> bool {
    let direct = payload
        .get("type")
        .and_then(|v| v.as_str())
        .map(|s| s.to_ascii_lowercase());
    let nested = payload
        .get("error")
        .and_then(|v| v.get("type"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_ascii_lowercase());
    matches!(direct.as_deref(), Some("permission_error"))
        || matches!(nested.as_deref(), Some("permission_error"))
}

async fn fetch_json(
    url: &str,
    token: &str,
    timeout: Duration,
    max_retries: u32,
) -> Result<serde_json::Value, ClaudeError> {
    let mut attempt = 0;
    loop {
        let req = crate::http_client()
            .get(url)
            .timeout(timeout)
            .bearer_auth(token)
            .header("anthropic-beta", OAUTH_BETA)
            .header("Accept", "application/json")
            .header("User-Agent", crate::USER_AGENT);
        let (retryable, failure) = match req.send().await {
            Ok(resp) => {
                let status = resp.status();
                let code = status.as_u16();
                if code == 429 {
                    return Err(ClaudeError::RateLimited(retry_after(resp.headers())));
                }
                let body = resp.text().await.map_err(|e| ClaudeError::Failed(e.into()))?;
                let payload: Option<serde_json::Value> = serde_json::from_str(&body).ok();
                if is_login_rejected(code, payload.as_ref()) {
                    return Err(ClaudeError::SessionExpired);
                }
                if status.is_success() {
                    let unreadable = Failure::Other("Claude usage: unreadable answer".into());
                    return payload.ok_or(ClaudeError::Failed(unreadable));
                }
                (code >= 500, Failure::Status(code))
            }
            Err(e) => {
                (e.is_timeout() || e.is_connect() || e.is_request() || e.is_body(), e.into())
            }
        };
        if !retryable || attempt >= max_retries {
            return Err(ClaudeError::Failed(failure));
        }
        sleep_backoff(attempt).await;
        attempt += 1;
    }
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Duration {
    let seconds = headers
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok());
    Duration::from_secs(seconds.unwrap_or(0))
}

async fn sleep_backoff(attempt: u32) {
    let ms = 400u64 * u64::from(attempt + 1);
    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
}

pub async fn fetch_usage(
    login: &Login,
    timeout_ms: u64,
    max_retries: u32,
) -> Result<ClaudeUsage, ClaudeError> {
    // Only Claude Code may renew this token: refreshing rotates it, which would
    // sign the CLI out.
    if login.is_expired() {
        return Err(ClaudeError::SessionExpired);
    }
    let timeout = request_timeout(timeout_ms);
    let payload = fetch_json(USAGE_URL, &login.access_token, timeout, max_retries).await?;
    Ok(ClaudeUsage {
        primary: parse_window(payload.get("five_hour")),
        secondary: parse_window(payload.get("seven_day")),
        scoped: parse_scoped_windows(&payload),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_login(dir: &Path, token: &str, org: Option<&str>, expires_at: i64) {
        std::fs::create_dir_all(dir).unwrap();
        let body = serde_json::json!({ "claudeAiOauth": {
            "accessToken": token, "organizationUuid": org, "expiresAt": expires_at,
            "accountUuid": format!("user-{token}"), "subscriptionType": "max" } });
        std::fs::write(dir.join(".credentials.json"), body.to_string()).unwrap();
    }

    #[test]
    fn answers_of_the_server() {
        let ask_within = |ms, url: &str| {
            tauri::async_runtime::block_on(fetch_json(url, "token", Duration::from_millis(ms), 1))
        };
        let ask = |answers| ask_within(30_000, &crate::tests::serve(answers));
        const DOWN: (&str, &str) = ("503 Service Unavailable", "");
        assert!(ask(&[DOWN, ("200 OK", "{}")]).is_ok());
        assert!(matches!(ask(&[DOWN, DOWN]), Err(ClaudeError::Failed(Failure::Status(503)))));
        let silent = ask_within(200, &crate::tests::serve(&[("", "")]));
        assert!(matches!(silent, Err(ClaudeError::Failed(Failure::TimedOut))));
        let nowhere = ask_within(30_000, "http://127.0.0.1:0/");
        assert!(matches!(nowhere, Err(ClaudeError::Failed(Failure::Offline))));
        // Asked again, the server would refuse for longer. It would be gone by then.
        let refused = ask(&[("429 Too Many Requests\r\nRetry-After: 90", "")]);
        assert!(matches!(refused, Err(ClaudeError::RateLimited(wait)) if wait.as_secs() == 90));
        assert!(matches!(ask(&[("401 Unauthorized", "{}")]), Err(ClaudeError::SessionExpired)));
    }

    #[test]
    fn only_an_answer_from_the_api_rejects_a_login() {
        let refusal = serde_json::json!({ "type": "error", "error": { "type": "permission_error" } });
        assert!(is_login_rejected(401, None));
        assert!(is_login_rejected(403, Some(&serde_json::json!({ "error": "account_session_invalid" }))));
        assert!(is_login_rejected(200, Some(&refusal)));
        assert!(!is_login_rejected(200, Some(&serde_json::json!([{ "uuid": "org" }]))));
        // A web page: Cloudflare, not the API.
        assert!(!is_login_rejected(403, None));
        assert!(!is_login_rejected(500, None));
    }

    #[test]
    fn login_follows_the_selected_account_only() {
        let root = std::env::temp_dir().join(format!("claude-login-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let account = |id: &str| ClaudeAccount {
            id: id.to_string(),
            home: root.join(id),
            email: Some(format!("{id}@example.com")),
            organization_uuid: Some(format!("org-{id}")),
        };
        let token = |selected: Option<&ClaudeAccount>| {
            resolve_login_in(&root, selected).map(|l| l.access_token)
        };
        write_login(&root.join(".claude"), "default", Some("org-a"), 100);
        write_login(&root.join("b"), "managed-b", None, 100);

        assert_eq!(token(None).as_deref(), Some("default"));
        assert_eq!(token(Some(&account("b"))).as_deref(), Some("managed-b"));
        // "a" has no managed token but is the account signed in to ~/.claude.
        assert_eq!(token(Some(&account("a"))).as_deref(), Some("default"));
        // "c" is signed in nowhere: never show another account's login for it.
        assert_eq!(token(Some(&account("c"))), None);
        // A leftover managed token loses to the fresher one.
        write_login(&root.join("a"), "stale-a", Some("org-a"), 1);
        assert_eq!(token(Some(&account("a"))).as_deref(), Some("default"));

        let b = resolve_login_in(&root, Some(&account("b"))).unwrap();
        assert_eq!(b.account_key(), "org-b/user-managed-b");
        assert_eq!(b.label().as_deref(), Some("b@example.com · Max"));
        assert!(b.is_expired());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_plan_goes_by_its_current_name() {
        let root = std::env::temp_dir().join(format!("claude-plan-{}", std::process::id()));
        write_login(&root.join(".claude"), "a", Some("org-a"), 100);
        let label = |account: &serde_json::Value| {
            let info = serde_json::json!({ "oauthAccount": account });
            std::fs::write(root.join(".claude.json"), info.to_string()).unwrap();
            resolve_login_in(&root, None).unwrap().label().unwrap()
        };
        let mut account = serde_json::json!({
            "emailAddress": "a@example.com", "organizationUuid": "org-a",
            "planDisplayName": "Ultra", "organizationRateLimitTier": "default_claude_max_20x"
        });
        assert_eq!(label(&account), "a@example.com · Ultra");
        // Saved by an older version of Claude Code.
        account["planDisplayName"] = serde_json::Value::Null;
        assert_eq!(label(&account), "a@example.com · Ultra");
        account["organizationRateLimitTier"] = "default_claude_max_5x".into();
        assert_eq!(label(&account), "a@example.com · Max");
        // Another account was signed in when it was saved.
        account["planDisplayName"] = "Pro".into();
        account["organizationUuid"] = "org-b".into();
        assert_eq!(label(&account), "a@example.com · Max");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn team_members_are_different_accounts() {
        let root = std::env::temp_dir().join(format!("claude-team-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        let login = serde_json::json!({ "claudeAiOauth": {
            "accessToken": "ann", "organizationUuid": "org-t", "subscriptionType": "team" } });
        std::fs::write(root.join(".claude/.credentials.json"), login.to_string()).unwrap();
        let info = serde_json::json!({ "oauthAccount": { "emailAddress": "Ann@example.com" } });
        std::fs::write(root.join(".claude.json"), info.to_string()).unwrap();
        let selected = |email: &str| {
            let account = ClaudeAccount {
                id: email.into(),
                home: root.join(email),
                email: Some(email.into()),
                organization_uuid: Some("org-t".into()),
            };
            resolve_login_in(&root, Some(&account))
        };
        let ann = selected("ann@example.com").unwrap();
        assert_eq!(ann.account_key(), "org-t/ann@example.com");
        assert!(selected("bob@example.com").is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_how_long_the_server_asks_to_wait() {
        let mut headers = reqwest::header::HeaderMap::new();
        assert_eq!(retry_after(&headers), Duration::ZERO);
        headers.insert("retry-after", "3584".parse().unwrap());
        assert_eq!(retry_after(&headers), Duration::from_secs(3584));
    }

    #[test]
    fn a_limit_the_plan_does_not_have_stays_empty() {
        let window = parse_window(Some(&serde_json::Value::Null));
        assert_eq!(window.used_percent, None);
    }

    #[test]
    fn parses_model_scoped_limits_only() {
        let payload = serde_json::json!({
            "limits": [
                { "kind": "session", "group": "session", "percent": 21,
                  "resets_at": "2099-01-01T00:00:00+00:00", "scope": null },
                { "kind": "weekly_all", "group": "weekly", "percent": 11,
                  "resets_at": "2099-01-01T00:00:00+00:00", "scope": null },
                { "kind": "weekly_scoped", "group": "weekly", "percent": 18.4,
                  "resets_at": "2099-01-01T00:00:00+00:00",
                  "scope": { "model": { "id": null, "display_name": "Fable" }, "surface": null } }
            ]
        });
        let scoped = parse_scoped_windows(&payload);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].label, "Fable");
        assert_eq!(scoped[0].window.used_percent, Some(18.0));
        assert!(scoped[0].window.reset_after_seconds.unwrap() > 0);
    }

    #[test]
    fn missing_limits_array_yields_empty() {
        assert!(parse_scoped_windows(&serde_json::json!({})).is_empty());
        assert!(parse_scoped_windows(&serde_json::json!({ "limits": "x" })).is_empty());
    }
}
