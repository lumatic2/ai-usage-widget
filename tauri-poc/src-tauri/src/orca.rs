//! Follows the account selected in Orca.
//!
//! Orca keeps every managed account in its own config dir and records the
//! selected one in a per-profile SQLite DB, so `~/.claude` / `~/.codex` alone
//! don't tell which account is in use. The DB is only ever read. Its layout is
//! private to Orca: anything unexpected degrades to the CLIs' own logins.

use crate::claude::{ClaudeUsage, ScopedWindow};
use crate::WindowSlice;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct ClaudeAccount {
    pub id: String,
    /// Orca-managed CLAUDE_CONFIG_DIR of the account.
    pub home: PathBuf,
    pub email: Option<String>,
    pub organization_uuid: Option<String>,
}

/// What Orca currently launches agents with. `None` = the CLI's own login.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub claude: Option<ClaudeAccount>,
    pub codex_home: Option<PathBuf>,
    pub orca_is_open: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileIndex {
    active_profile_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManagedClaude {
    id: String,
    email: Option<String>,
    organization_uuid: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManagedCodex {
    id: String,
    managed_home_path: Option<PathBuf>,
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| PathBuf::from(appdata).join("orca"))
}

const INDEX: &str = "orca-profile-index.json";

pub fn is_installed() -> bool {
    data_dir().is_some_and(|dir| dir.join(INDEX).exists())
}

/// `Ok(default)` when Orca isn't installed; `Err` when its state exists but
/// can't be read right now, so the caller can keep the previous selection.
pub fn read_selection(orca_dir: &Path) -> Result<Selection, String> {
    let index_path = orca_dir.join(INDEX);
    if !index_path.exists() {
        return Ok(Selection::default());
    }
    let raw = std::fs::read_to_string(&index_path).map_err(|e| e.to_string())?;
    let index: ProfileIndex = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let db_path = orca_dir
        .join("profiles")
        .join(&index.active_profile_id)
        .join("profile-state.db");
    if !db_path.exists() {
        return Ok(Selection::default());
    }

    // While Orca is closed there is no WAL file.
    let orca_is_open = db_path.with_extension("db-wal").exists();
    let db = open_read_only(&db_path, orca_is_open)?;
    db.busy_timeout(Duration::from_millis(500))
        .map_err(|e| e.to_string())?;
    let settings: String = db
        .query_row(
            "SELECT payload FROM profile_state_documents WHERE domain = 'settings'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let settings: serde_json::Value = serde_json::from_str(&settings).map_err(|e| e.to_string())?;
    let selection = parse_settings(orca_dir, &settings);
    Ok(Selection { orca_is_open, ..selection })
}

fn open_read_only(db_path: &Path, orca_is_open: bool) -> Result<Connection, String> {
    let mut uri = url::Url::from_file_path(db_path).map_err(|_| "invalid database path")?;
    // Without a WAL file, even a read-only open would create `-wal`/`-shm` files
    // in Orca's folder. `immutable` doesn't.
    uri.set_query(Some(if orca_is_open { "mode=ro" } else { "immutable=1" }));
    Connection::open_with_flags(
        uri.as_str(),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| e.to_string())
}

/// The per-runtime map wins over the legacy scalar, including an explicit null
/// ("use the CLI's own login").
fn active_id<'a>(settings: &'a serde_json::Value, provider: &str) -> Option<&'a str> {
    settings
        .get(format!("active{provider}ManagedAccountIdsByRuntime"))
        .and_then(|by_runtime| by_runtime.get("host"))
        .or_else(|| settings.get(format!("active{provider}ManagedAccountId")))
        .and_then(|id| id.as_str())
}

fn accounts<T: serde::de::DeserializeOwned>(settings: &serde_json::Value, key: &str) -> Vec<T> {
    settings
        .get(key)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|account| T::deserialize(account).ok())
        .collect()
}

fn parse_settings(orca_dir: &Path, settings: &serde_json::Value) -> Selection {
    let claude = active_id(settings, "Claude").and_then(|id| {
        accounts::<ManagedClaude>(settings, "claudeManagedAccounts")
            .into_iter()
            .find(|account| account.id == id)
            .map(|account| ClaudeAccount {
                home: orca_dir.join("claude-profiles").join(&account.id).join("home"),
                id: account.id,
                email: account.email,
                organization_uuid: account.organization_uuid,
            })
    });
    let codex_home = active_id(settings, "Codex").and_then(|id| {
        accounts::<ManagedCodex>(settings, "codexManagedAccounts")
            .into_iter()
            .find(|account| account.id == id)
            .map(|account| {
                account
                    .managed_home_path
                    .unwrap_or_else(|| orca_dir.join("codex-accounts").join(&account.id).join("home"))
            })
    });
    Selection { claude, codex_home, ..Selection::default() }
}

/// What a running Orca knows about the limits of its selected Claude account.
pub struct ClaudeLimits {
    /// Its last reading, and when it was taken.
    pub reading: Option<(ClaudeUsage, DateTime<Utc>)>,
    /// Anthropic refused Orca's last call, and Orca won't repeat it before then.
    pub refused_until: Option<DateTime<Utc>>,
    /// A new reading is on its way.
    is_fetching: bool,
}

/// Ask Orca's CLI for the limits of the selected account (`None`: the CLI's own
/// login). Orca renews a reading older than 5 minutes first, if it may.
pub async fn claude_limits(account_id: Option<&str>) -> Option<ClaudeLimits> {
    let ask = async {
        loop {
            let mut command = tokio::process::Command::new("orca");
            command
                .args(["account", "list", "--json"])
                .stdin(Stdio::null())
                .kill_on_drop(true);
            #[cfg(windows)]
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
            let output = command.output().await.ok()?;
            let limits = parse_claude_limits(&output.stdout, account_id)?;
            if !limits.is_fetching {
                return Some(limits);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(15), ask).await.ok()?
}

fn parse_claude_limits(json: &[u8], account_id: Option<&str>) -> Option<ClaudeLimits> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Window {
        used_percent: f64,
        resets_at: Option<i64>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Account {
        account_id: Option<String>,
        runtime: String,
    }
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct Metadata {
        reading_account: Option<Account>,
        attempted_account: Option<Account>,
        failure_kind: Option<String>,
        retry_at_ms: Option<i64>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Claude {
        status: String,
        session: Option<Window>,
        weekly: Option<Window>,
        fable_weekly: Option<Window>,
        updated_at: i64,
        usage_metadata: Option<Metadata>,
    }

    let reply: serde_json::Value = serde_json::from_slice(json).ok()?;
    let claude = Claude::deserialize(reply.pointer("/result/rateLimits/claude")?).ok()?;
    let metadata = claude.usage_metadata.unwrap_or_default();
    // Around a switch, Orca's answer can be about the other account.
    let is_ours = |account: Option<Account>| {
        account.is_some_and(|a| a.runtime == "host" && a.account_id.as_deref() == account_id)
    };

    let slice = |window: Option<Window>| {
        window.map_or_else(WindowSlice::default, |w| {
            let reset = w.resets_at.map(|at| ((at - claude.updated_at) / 1000).max(0));
            WindowSlice {
                // Already reset by then: the percentage is of the time before.
                used_percent: (reset != Some(0))
                    .then(|| w.used_percent.round().clamp(0.0, 100.0)),
                reset_after_seconds: reset,
            }
        })
    };
    let usage = ClaudeUsage {
        primary: slice(claude.session),
        secondary: slice(claude.weekly),
        scoped: claude
            .fable_weekly
            .map(|fable| ScopedWindow { label: "Fable".into(), window: slice(Some(fable)) })
            .into_iter()
            .collect(),
    };
    let has_reading = usage.known_limits() > 0 && is_ours(metadata.reading_account);
    let was_refused = metadata.failure_kind.as_deref() == Some("rate-limited")
        && is_ours(metadata.attempted_account);
    let time = DateTime::from_timestamp_millis;
    Some(ClaudeLimits {
        reading: time(claude.updated_at).filter(|_| has_reading).map(|taken_at| (usage, taken_at)),
        refused_until: time(metadata.retry_at_ms.unwrap_or(0)).filter(|_| was_refused),
        is_fetching: claude.status == "fetching",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn settings(claude: serde_json::Value, codex: serde_json::Value) -> serde_json::Value {
        json!({
            "claudeManagedAccounts": [
                { "id": "a", "email": "a@example.com", "organizationUuid": "org-a" },
                { "id": "b", "email": "b@example.com", "organizationUuid": "org-b" }
            ],
            "codexManagedAccounts": [{ "id": "c", "managedHomePath": "X:/codex/c/home" }],
            "activeClaudeManagedAccountIdsByRuntime": { "host": claude, "wsl": {} },
            "activeCodexManagedAccountIdsByRuntime": { "host": codex, "wsl": {} }
        })
    }

    #[test]
    fn resolves_the_selected_accounts() {
        let s = parse_settings(Path::new("X:/orca"), &settings(json!("b"), json!("c")));
        let claude = s.claude.unwrap();
        assert_eq!(claude.organization_uuid.as_deref(), Some("org-b"));
        assert_eq!(claude.home, Path::new("X:/orca/claude-profiles/b/home"));
        assert_eq!(s.codex_home, Some(PathBuf::from("X:/codex/c/home")));
    }

    #[test]
    fn takes_only_what_orca_says_about_the_same_account() {
        let on_host = |id: serde_json::Value| json!({ "accountId": id, "runtime": "host" });
        let ask = |claude: serde_json::Value, id: Option<&str>| {
            let reply = json!({ "ok": true, "result": { "rateLimits": { "claude": claude } } });
            parse_claude_limits(reply.to_string().as_bytes(), id).unwrap()
        };
        let mut claude = json!({
            "status": "ok",
            "session": { "usedPercent": 61, "resetsAt": 1_798_193_999_000_i64 },
            "weekly": { "usedPercent": 7, "windowMinutes": 10080, "resetsAt": 1_798_729_200_000_i64 },
            "fableWeekly": { "usedPercent": 0.4, "resetsAt": null },
            "updatedAt": 1_798_194_000_000_i64,
            "usageMetadata": { "readingAccount": on_host(json!("a")) }
        });
        let limits = ask(claude.clone(), Some("a"));
        assert!(limits.refused_until.is_none() && !limits.is_fetching);
        let (usage, taken_at) = limits.reading.unwrap();
        assert_eq!(taken_at.timestamp(), 1_798_194_000);
        // Was already reset by then.
        assert_eq!(usage.primary.used_percent, None);
        assert_eq!(usage.primary.reset_after_seconds, Some(0));
        assert_eq!(usage.secondary.used_percent, Some(7.0));
        assert_eq!(usage.secondary.reset_after_seconds, Some(535_200));
        assert_eq!(usage.scoped[0].label, "Fable");
        assert_eq!(usage.scoped[0].window.used_percent, Some(0.0));
        assert!(ask(claude.clone(), Some("b")).reading.is_none());
        assert!(ask(claude.clone(), None).reading.is_none());

        // Refused, but the reading from before still stands.
        claude["status"] = json!("error");
        claude["usageMetadata"] = json!({
            "readingAccount": on_host(json!(null)), "attemptedAccount": on_host(json!(null)),
            "failureKind": "rate-limited", "retryAtMs": 1_798_194_300_000_i64
        });
        let limits = ask(claude.clone(), None);
        assert!(limits.reading.is_some());
        assert_eq!(limits.refused_until.unwrap().timestamp(), 1_798_194_300);
        assert!(ask(claude.clone(), Some("a")).refused_until.is_none());
        claude["usageMetadata"]["readingAccount"]["runtime"] = json!("wsl");
        assert!(ask(claude, None).reading.is_none());

        // Right after a switch.
        let claude = json!({ "status": "fetching", "session": null, "weekly": null, "updatedAt": 0 });
        let limits = ask(claude, Some("a"));
        assert!(limits.is_fetching && limits.reading.is_none());
        assert!(parse_claude_limits(br#"{"ok":false}"#, None).is_none());
    }

    #[test]
    fn null_selection_means_the_cli_login() {
        let mut v = settings(json!(null), json!(null));
        // A stale legacy scalar must not override the explicit null.
        v["activeClaudeManagedAccountId"] = json!("a");
        assert_eq!(parse_settings(Path::new("X:/orca"), &v), Selection::default());
    }

    #[test]
    fn falls_back_to_the_legacy_scalar_and_ignores_unknown_ids() {
        let mut v = settings(json!(null), json!("gone"));
        v.as_object_mut().unwrap().remove("activeClaudeManagedAccountIdsByRuntime");
        v["activeClaudeManagedAccountId"] = json!("a");
        let s = parse_settings(Path::new("X:/orca"), &v);
        assert_eq!(s.claude.unwrap().email.as_deref(), Some("a@example.com"));
        assert_eq!(s.codex_home, None);
    }

    #[test]
    fn reads_the_active_profile_db_and_follows_a_switch() {
        // Spaces, `#`, `%` and Hangul must survive the trip through a file URI.
        let dir = std::env::temp_dir().join(format!("orca 100% #계정 {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(read_selection(&dir), Ok(Selection::default()));

        let profile = dir.join("profiles").join("p1");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(dir.join("orca-profile-index.json"), r#"{"activeProfileId":"p1"}"#).unwrap();
        // The writer stays open in WAL mode, as a running Orca does.
        let writer = Connection::open(profile.join("profile-state.db")).unwrap();
        writer
            .execute_batch(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE profile_state_documents (domain TEXT PRIMARY KEY, payload TEXT);",
            )
            .unwrap();
        assert!(read_selection(&dir).is_err());

        for id in ["a", "b"] {
            writer
                .execute(
                    "INSERT OR REPLACE INTO profile_state_documents VALUES ('settings', ?1)",
                    [settings(json!(id), json!(null)).to_string()],
                )
                .unwrap();
            let selection = read_selection(&dir).unwrap();
            assert!(selection.orca_is_open);
            let home = selection.claude.unwrap().home;
            assert_eq!(home, dir.join("claude-profiles").join(id).join("home"));
        }

        drop(writer);
        let files = || std::fs::read_dir(&profile).unwrap().count();
        assert_eq!(files(), 1);
        assert!(!read_selection(&dir).unwrap().orca_is_open);
        let home = read_selection(&dir).unwrap().claude.unwrap().home;
        assert_eq!(home, dir.join("claude-profiles").join("b").join("home"));
        assert_eq!(files(), 1, "reading must not leave files in Orca's folder");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
