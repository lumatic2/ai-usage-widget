mod claude;
mod claude_cache;
mod codex;
mod gemini;
mod orca;
mod pc;
mod secure;
mod widget_core;
mod window;

use chrono::{DateTime, Utc};
use claude_cache::ClaudeCache;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long an old reading may stand in when no newer one can be had. Longer than
/// a rate limit lasts.
const LAST_GOOD_TTL: Duration = Duration::from_secs(3 * 60 * 60);
const WATCH_INTERVAL: Duration = Duration::from_secs(5);
/// How often the PC's load is measured.
const PC_INTERVAL: Duration = Duration::from_secs(5);
/// Orca doesn't renew a reading younger than this, so there is no news sooner.
const ORCA_INTERVAL: Duration = Duration::from_secs(5 * 60);
use tauri::{Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

/// What can be switched off within the panels. The pages use the same names.
const PARTS: [&str; 11] = [
    "claudeFiveHour",
    "claudeWeekly",
    "claudeModels",
    "codexFiveHour",
    "codexWeekly",
    "pcCpu",
    "pcRam",
    "pcGpu",
    "pcWaiting",
    "account",
    "reset",
];

pub(crate) fn home_dir() -> PathBuf {
    std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default().into()
}

/// One client for the whole process: building one loads the OS trust store, and
/// sharing it keeps connections alive between refreshes.
pub(crate) fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

// ---- State shapes (camelCase to match the renderer) ----

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WindowSlice {
    pub used_percent: Option<f64>,
    pub reset_after_seconds: Option<i64>,
}

impl WindowSlice {
    /// This reading `elapsed` later. A window that was reset since then stays,
    /// but its old percentage no longer applies.
    pub(crate) fn aged(&self, elapsed: Duration) -> WindowSlice {
        let Some(reset) = self.reset_after_seconds.filter(|reset| *reset > 0) else {
            return self.clone();
        };
        let left = (reset - elapsed.as_secs() as i64).max(0);
        WindowSlice {
            used_percent: self.used_percent.filter(|_| left > 0),
            reset_after_seconds: Some(left),
        }
    }
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct ClaudeState {
    is_configured: bool,
    needs_login: bool,
    /// The panel follows a Claude Code login, which Claude Code itself renews.
    uses_cli_login: bool,
    /// Signing in to claude.ai would bring this account's limits, too.
    can_sign_in_here: bool,
    primary: WindowSlice,
    secondary: WindowSlice,
    error: Option<String>,
    is_cached: bool,
    /// Age of a cached reading.
    age_seconds: Option<u64>,
    account_label: Option<String>,
    scoped: Vec<claude::ScopedWindow>,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct CodexState {
    is_configured: bool,
    needs_login: bool,
    primary: WindowSlice,
    secondary: WindowSlice,
    error: Option<String>,
    is_cached: bool,
    /// Age of a cached reading.
    age_seconds: Option<u64>,
    account_email: Option<String>,
    plan_type: String,
}

/// `None`: the panel is switched off, so it isn't read.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct WidgetState {
    codex: Option<CodexState>,
    claude: Option<ClaudeState>,
    gemini: Option<GeminiState>,
    /// Which accounts the numbers belong to — internal, for alert bookkeeping.
    #[serde(skip)]
    claude_key: String,
    #[serde(skip)]
    codex_key: String,
}

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
struct GeminiState {
    is_configured: bool,
    cloud_available: bool,
    plan_type: Option<String>,
    quotas: Vec<gemini::GeminiQuotaEntry>,
    cloud_error: Option<String>,
    needs_login: bool,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PublicSettings {
    display_mode: String,
    show_claude: bool,
    show_codex: bool,
    #[serde(default = "default_show_gemini")]
    show_gemini: bool,
    /// Shown only if something measures the PC. See [`pc`].
    #[serde(default = "default_show_pc")]
    show_pc: bool,
    /// How many of the biggest users to name below each PC bar.
    #[serde(default = "default_pc_users")]
    pc_users: u32,
    /// Those of [`PARTS`] that are switched off.
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default = "default_ui_scale")]
    ui_scale: f32,
    enable_usage_alerts: bool,
    usage_alert_thresholds: Vec<u32>,
    refresh_interval_ms: u64,
    open_on_startup: bool,
    always_on_top: bool,
    fetch_timeout_ms: u64,
    fetch_retries: u32,
    x: i32,
    y: i32,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    cached_org_uuid: Option<String>,
    #[serde(default)]
    claude_session_key: Option<String>,
    #[serde(default)]
    claude_account_label: Option<String>,
    /// Which Claude account feeds the panel: "auto" (the account selected in
    /// Orca, else Claude Code's own login), "oauth" (always Claude Code's own
    /// login), or "cookie" (the claude.ai web login).
    #[serde(default = "default_claude_source")]
    claude_source: String,
    #[serde(default)]
    consent_accepted: bool,
    #[serde(default = "default_language")]
    language: String,
}

fn default_language() -> String {
    "en".into()
}

fn default_claude_source() -> String {
    "auto".into()
}

fn default_show_gemini() -> bool {
    false
}

fn default_show_pc() -> bool {
    true
}

fn default_pc_users() -> u32 {
    1
}

fn default_ui_scale() -> f32 {
    1.0
}

impl Default for PublicSettings {
    fn default() -> Self {
        PublicSettings {
            display_mode: "used".into(),
            show_claude: true,
            show_codex: true,
            show_gemini: false,
            show_pc: true,
            pc_users: default_pc_users(),
            hidden: Vec::new(),
            ui_scale: 1.0,
            enable_usage_alerts: true,
            usage_alert_thresholds: vec![30, 60, 80, 90],
            refresh_interval_ms: 60_000,
            open_on_startup: true,
            always_on_top: true,
            fetch_timeout_ms: 8_000,
            fetch_retries: 2,
            x: 40,
            y: 40,
            width: None,
            height: None,
            cached_org_uuid: None,
            claude_session_key: None,
            claude_account_label: None,
            claude_source: default_claude_source(),
            consent_accepted: false,
            language: default_language(),
        }
    }
}

struct AppState {
    settings: Mutex<PublicSettings>,
    settings_path: PathBuf,
    /// Window moves only mark this; the watcher writes the file.
    settings_dirty: AtomicBool,
    alert_state: Mutex<UsageAlertState>,
    last_codex_good: Mutex<Option<Cached<codex::CodexUsage>>>,
    claude_cache: Mutex<ClaudeCache>,
    /// Last account selection successfully read from Orca.
    orca: Mutex<orca::Selection>,
    orca_answer: Mutex<Option<OrcaAnswer>>,
    /// One refresh at a time, so a slow one can't overwrite a newer account's
    /// numbers.
    refresh_lock: tokio::sync::Mutex<()>,
}

impl AppState {
    fn keep_claude_reading(
        &self,
        account: &str,
        usage: claude::ClaudeUsage,
        taken_at: DateTime<Utc>,
    ) {
        if let Ok(mut cache) = self.claude_cache.lock() {
            cache.keep(account, usage, taken_at, Utc::now());
        }
    }
}

/// What Orca last said about a Claude account.
struct OrcaAnswer {
    account: String,
    at: Instant,
    refused_until: Option<DateTime<Utc>>,
}

/// Last good reading, valid only for the account it was fetched for.
struct Cached<T> {
    account_key: String,
    fetched_at: Instant,
    usage: T,
}

fn store_cache<T>(slot: &Mutex<Option<Cached<T>>>, account_key: &str, usage: T) {
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(Cached {
            account_key: account_key.to_string(),
            fetched_at: Instant::now(),
            usage,
        });
    }
}

fn read_cache<T: Clone>(
    slot: &Mutex<Option<Cached<T>>>,
    account_key: &str,
) -> Option<(T, Duration)> {
    let guard = slot.lock().ok()?;
    let cached = guard.as_ref()?;
    let elapsed = cached.fetched_at.elapsed();
    (cached.account_key == account_key && elapsed <= LAST_GOOD_TTL)
        .then(|| (cached.usage.clone(), elapsed))
}

#[derive(Default)]
struct UsageAlertState {
    codex: AccountAlerts,
    claude: AccountAlerts,
}

#[derive(Default)]
struct AccountAlerts {
    account_key: String,
    primary: WindowAlertSlot,
    secondary: WindowAlertSlot,
}

impl AccountAlerts {
    /// Alerts already shown for one account say nothing about another.
    fn for_account(&mut self, account_key: &str) -> &mut Self {
        if self.account_key != account_key {
            *self = AccountAlerts {
                account_key: account_key.to_string(),
                ..AccountAlerts::default()
            };
        }
        self
    }
}

#[derive(Default)]
struct WindowAlertSlot {
    last_value: Option<f64>,
    notified: std::collections::BTreeSet<u32>,
}

fn load_from_disk(path: &PathBuf) -> PublicSettings {
    let mut loaded: PublicSettings = std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<PublicSettings>(&raw).ok())
        .unwrap_or_default();
    // Decrypt at-rest sessionKey if it was protected on a previous save.
    if let Some(sk) = loaded.claude_session_key.as_deref() {
        if secure::is_protected(sk) {
            loaded.claude_session_key = secure::unprotect(sk);
        }
    }
    sanitize(loaded)
}

fn save_to_disk(path: &PathBuf, settings: &PublicSettings) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Encrypt sessionKey at rest. In-memory copy stays plaintext for the running session.
    let mut to_persist = settings.clone();
    if let Some(sk) = to_persist.claude_session_key.as_deref() {
        if !sk.is_empty() && !secure::is_protected(sk) {
            if let Some(enc) = secure::protect(sk) {
                to_persist.claude_session_key = Some(enc);
            }
        }
    }
    if let Ok(json) = serde_json::to_string_pretty(&to_persist) {
        let _ = std::fs::write(path, json);
    }
}

/// The accounts the panels should show right now.
struct Accounts {
    /// Whose Claude limits these are; empty while unknown.
    claude_key: String,
    claude_login: Option<claude::Login>,
    /// Org the Claude panel must belong to, when known.
    claude_org: Option<String>,
    /// Org of the claude.ai web login.
    web_org: Option<String>,
    /// Name of the account when there is no login to take it from.
    fallback_label: Option<String>,
    uses_cli_login: bool,
    /// Orca can be asked about the Claude account.
    orca_is_open: bool,
    /// Orca's id of the Claude account; none for Claude Code's own login.
    orca_claude_id: Option<String>,
    codex_home: PathBuf,
}

fn resolve_accounts(state: &AppState, settings: &PublicSettings) -> Accounts {
    let selection = {
        let read = orca::data_dir().map(|dir| orca::read_selection(&dir));
        match state.orca.lock() {
            Ok(mut last) => {
                // Unreadable right now (Orca is writing): keep the last answer.
                if let Some(Ok(current)) = read {
                    *last = current;
                }
                last.clone()
            }
            Err(_) => orca::Selection::default(),
        }
    };
    let codex_home = selection.codex_home.unwrap_or_else(codex::default_home);
    let web_label = || {
        has_web_login(settings).then(|| {
            settings.claude_account_label.clone().unwrap_or_else(|| "claude.ai session".into())
        })
    };
    if settings.claude_source == "cookie" {
        return Accounts {
            claude_key: settings.cached_org_uuid.clone().unwrap_or_default(),
            claude_login: None,
            claude_org: settings.cached_org_uuid.clone(),
            web_org: settings.cached_org_uuid.clone(),
            fallback_label: web_label(),
            uses_cli_login: false,
            orca_is_open: false,
            orca_claude_id: None,
            codex_home,
        };
    }
    let follows_orca = settings.claude_source == "auto";
    let selected = selection.claude.filter(|_| follows_orca);
    let login = claude::resolve_login(selected.as_ref());
    let uses_cli_login = login.is_some() || selected.is_some();
    let claude_key = match (&login, &selected) {
        (Some(login), _) => login.account_key(),
        (None, Some(account)) => {
            claude::account_key(account.organization_uuid.as_deref(), account.email.as_deref())
        }
        (None, None) => settings.cached_org_uuid.clone().unwrap_or_default(),
    };
    Accounts {
        claude_key,
        claude_org: login
            .as_ref()
            .and_then(|l| l.organization_uuid.clone())
            .or_else(|| selected.as_ref().and_then(|a| a.organization_uuid.clone())),
        web_org: settings.cached_org_uuid.clone(),
        uses_cli_login,
        orca_is_open: selection.orca_is_open && follows_orca && uses_cli_login,
        orca_claude_id: selected.as_ref().map(|a| a.id.clone()),
        fallback_label: match selected {
            Some(account) => account.email,
            None => web_label(),
        },
        claude_login: login,
        codex_home,
    }
}

fn has_web_login(settings: &PublicSettings) -> bool {
    settings.claude_session_key.as_deref().is_some_and(|key| !key.is_empty())
}

impl Accounts {
    fn claude_label(&self) -> Option<String> {
        match &self.claude_login {
            Some(login) => login.label(),
            None => self.fallback_label.clone(),
        }
    }

    fn codex_key(&self) -> String {
        let id = codex::identity(&self.codex_home).map(|(id, _)| id);
        id.filter(|id| !id.is_empty())
            .unwrap_or_else(|| self.codex_home.display().to_string())
    }

    /// Changes when an account is switched or its token renewed. Deliberately
    /// not file mtimes: Claude Code rewrites `.claude.json` every few seconds.
    fn fingerprint(&self) -> impl PartialEq {
        (
            self.claude_key.clone(),
            self.claude_login.as_ref().map(|l| l.access_token.clone()),
            self.codex_home.clone(),
            codex::identity(&self.codex_home),
        )
    }
}

/// `now`: the user asked for new readings, even if the last ones are fresh.
async fn build_widget_state(
    app: &tauri::AppHandle,
    settings: &PublicSettings,
    now: bool,
) -> WidgetState {
    let state = app.state::<AppState>();
    if !settings.consent_accepted {
        return WidgetState {
            codex: None,
            claude: None,
            gemini: None,
            claude_key: String::new(),
            codex_key: String::new(),
        };
    }
    let accounts = resolve_accounts(&state, settings);
    let codex_future = async {
        if settings.show_codex {
            Some(fetch_codex_panel(&state, settings, &accounts).await)
        } else {
            None
        }
    };
    let claude_future = async {
        if settings.show_claude {
            Some(fetch_claude_panel(app, &state, settings, &accounts, now).await)
        } else {
            None
        }
    };
    let gemini_future = async {
        if settings.show_gemini {
            Some(build_gemini_state(
                gemini::fetch_quota(settings.fetch_timeout_ms, settings.fetch_retries).await,
            ))
        } else {
            None
        }
    };
    let (codex, claude, gemini) = tokio::join!(codex_future, claude_future, gemini_future);
    WidgetState {
        codex,
        claude,
        gemini,
        codex_key: accounts.codex_key(),
        claude_key: accounts.claude_key,
    }
}

async fn fetch_codex_panel(
    state: &AppState,
    settings: &PublicSettings,
    accounts: &Accounts,
) -> CodexState {
    let key = accounts.codex_key();
    let result = codex::fetch_usage(
        &accounts.codex_home,
        settings.fetch_timeout_ms,
        settings.fetch_retries,
    )
    .await;
    let error = result.as_ref().err().map(|e| e.to_string());
    let mut panel = CodexState { is_configured: true, error, ..CodexState::default() };
    let usage = match result {
        Ok(usage) => {
            store_cache(&state.last_codex_good, &key, usage.clone());
            Some(usage)
        }
        Err(codex::CodexError::NotConfigured) => {
            panel.is_configured = false;
            panel.error = None;
            None
        }
        Err(codex::CodexError::SessionExpired) => {
            panel.needs_login = true;
            None
        }
        Err(codex::CodexError::Other(_)) => {
            let last = read_cache(&state.last_codex_good, &key)
                .map(|(usage, age)| {
                    let primary = usage.primary.aged(age);
                    let secondary = usage.secondary.aged(age);
                    (codex::CodexUsage { primary, secondary, ..usage }, age)
                })
                .filter(|(usage, _)| {
                    usage.primary.used_percent.or(usage.secondary.used_percent).is_some()
                });
            panel.is_cached = last.is_some();
            panel.age_seconds = last.as_ref().map(|(_, age)| age.as_secs());
            last.map(|(usage, _)| usage)
        }
    };
    if let Some(usage) = usage {
        panel.plan_type = usage.plan_type;
        panel.primary = usage.primary;
        panel.secondary = usage.secondary;
        panel.account_email = usage.account_email;
    }
    panel
}

async fn fetch_claude_panel(
    app: &tauri::AppHandle,
    state: &AppState,
    settings: &PublicSettings,
    accounts: &Accounts,
    now: bool,
) -> ClaudeState {
    let mut account = accounts.claude_key.clone();
    let is_fresh = |account: &str| {
        let cache = state.claude_cache.lock();
        cache.is_ok_and(|cache| cache.is_fresh(account, Utc::now()))
    };
    let mut error = None;
    if now || !is_fresh(&account) {
        match read_claude(app, state, settings, accounts, now).await {
            Ok(read) => account = read,
            Err(e) => error = Some(e),
        }
    }

    let mut panel = ClaudeState {
        is_configured: true,
        uses_cli_login: accounts.uses_cli_login,
        can_sign_in_here: settings.claude_source == "cookie"
            || accepts_web_login(settings, accounts, accounts.claude_org.as_deref()),
        account_label: accounts.claude_label(),
        error: error.as_ref().map(|e| e.to_string()),
        ..ClaudeState::default()
    };
    match error {
        Some(claude::ClaudeError::NotConfigured) => {
            panel.is_configured = false;
            return panel;
        }
        // Old numbers would hide that the user has to sign in again.
        Some(claude::ClaudeError::SessionExpired) => {
            panel.needs_login = true;
            return panel;
        }
        _ => {}
    }
    let last = state.claude_cache.lock().ok().and_then(|cache| cache.reading(&account, Utc::now()));
    if let Some((usage, age)) = last {
        panel.is_cached = error.is_some();
        panel.age_seconds = error.map(|_| age.as_secs());
        panel.primary = usage.primary;
        panel.secondary = usage.secondary;
        panel.scoped = usage.scoped;
    }
    panel
}

fn build_gemini_state(
    cloud_result: Result<gemini::GeminiQuotaResponse, gemini::GeminiError>,
) -> GeminiState {
    let (cloud_available, plan_type, quotas, cloud_error, needs_login) = match cloud_result {
        Ok(resp) => (true, resp.plan_type, resp.quotas, None, false),
        Err(gemini::GeminiError::NotConfigured) => (false, None, Vec::new(), None, false),
        Err(gemini::GeminiError::SessionExpired) => (
            false,
            None,
            Vec::new(),
            Some("Gemini session expired — run `gemini` CLI to refresh".into()),
            true,
        ),
        Err(gemini::GeminiError::Other(msg)) => (false, None, Vec::new(), Some(msg), false),
    };

    GeminiState {
        is_configured: cloud_available,
        cloud_available,
        plan_type,
        quotas,
        cloud_error,
        needs_login,
    }
}

/// Whether Windows starts the widget at logon. That can be switched off, and on
/// again, in the Task Manager, too. `None`: never registered.
#[cfg(windows)]
fn starts_at_logon(app: &tauri::AppHandle) -> Option<bool> {
    let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let entries = windows_registry::CURRENT_USER.open(run).ok()?;
    entries.get_string(&app.package_info().name).ok()?;
    app.autolaunch().is_enabled().ok()
}

#[cfg(not(windows))]
fn starts_at_logon(_app: &tauri::AppHandle) -> Option<bool> {
    None
}

fn sync_autostart(app: &tauri::AppHandle, want_enabled: bool) {
    // A dev build must not take over the logon entry.
    if cfg!(debug_assertions) {
        return;
    }
    let manager = app.autolaunch();
    if want_enabled {
        // Always rewrite: the entry may still point at an older copy of the exe.
        let _ = manager.enable();
    } else if manager.is_enabled().unwrap_or(false) {
        let _ = manager.disable();
    }
}

/// The highest threshold newly reached. Lower ones reached in the same step
/// are marked as done rather than announced one by one.
fn check_thresholds(
    slot: &mut WindowAlertSlot,
    used_percent: Option<f64>,
    thresholds: &[u32],
) -> Option<u32> {
    let value = used_percent?;
    if widget_core::did_usage_window_reset(slot.last_value, used_percent) {
        slot.notified.clear();
    }
    slot.last_value = Some(value);
    thresholds
        .iter()
        .copied()
        .filter(|t| value >= f64::from(*t) && slot.notified.insert(*t))
        .max()
}

/// Fetch and publish the limits of the current accounts.
async fn refresh(app: &tauri::AppHandle, now: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let _one_at_a_time = state.refresh_lock.lock().await;
    if now {
        // The numbers may well stay the same.
        let _ = app.emit("refreshing", ());
    }
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let widget_state = build_widget_state(app, &settings, now).await;
    emit_usage_update(app, &settings, widget_state);
    Ok(())
}

/// Refresh without keeping the caller waiting.
fn refresh_in_background(app: &tauri::AppHandle, now: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { refresh(&app, now).await });
}

fn settings(app: &tauri::AppHandle) -> PublicSettings {
    let state = app.state::<AppState>();
    let settings = state.settings.lock();
    settings.map(|settings| settings.clone()).unwrap_or_default()
}

/// Words outside of the pages, in the chosen language.
fn text(app: &tauri::AppHandle, english: &'static str, korean: &'static str) -> &'static str {
    if settings(app).language == "ko" { korean } else { english }
}

fn emit_usage_update(app: &tauri::AppHandle, settings: &PublicSettings, state: WidgetState) {
    dispatch_alerts(app, settings, &state);
    let _ = app.emit("widget-state", state);
}

fn dispatch_alerts(app: &tauri::AppHandle, settings: &PublicSettings, state: &WidgetState) {
    if !settings.enable_usage_alerts {
        return;
    }
    let Some(app_state) = app.try_state::<AppState>() else { return; };
    let mut alerts = Vec::new();
    {
        let Ok(mut guard) = app_state.alert_state.lock() else { return; };
        let guard = &mut *guard;
        let thresholds = &settings.usage_alert_thresholds;
        let panels = [
            (
                "Codex",
                &mut guard.codex,
                &state.codex_key,
                state.codex.as_ref().map(|panel| (&panel.primary, &panel.secondary)),
            ),
            (
                "Claude",
                &mut guard.claude,
                &state.claude_key,
                state.claude.as_ref().map(|panel| (&panel.primary, &panel.secondary)),
            ),
        ];
        for (name, alerts_shown, account_key, limits) in panels {
            let Some((primary, secondary)) = limits else { continue };
            // No reading, no news — and the account may be unknown just now.
            if primary.used_percent.is_none() && secondary.used_percent.is_none() {
                continue;
            }
            let shown = alerts_shown.for_account(account_key);
            for (limit, slot, usage) in [
                (Limit::FiveHour, &mut shown.primary, primary),
                (Limit::Weekly, &mut shown.secondary, secondary),
            ] {
                if settings.hidden.contains(&limit.part(name)) {
                    continue;
                }
                if let Some(percent) = check_thresholds(slot, usage.used_percent, thresholds) {
                    alerts.push(limit.alert(
                        name,
                        percent,
                        usage.reset_after_seconds,
                        settings.language == "ko",
                    ));
                }
            }
        }
    }
    for (title, text) in alerts {
        let toast = app.notification().builder().title(title);
        let _ = match text {
            Some(text) => toast.body(text),
            None => toast,
        }
        .show();
    }
}

#[derive(Clone, Copy)]
enum Limit {
    FiveHour,
    Weekly,
}

impl Limit {
    /// Its name in [`PARTS`].
    fn part(self, panel: &str) -> String {
        let limit = match self {
            Limit::FiveHour => "FiveHour",
            Limit::Weekly => "Weekly",
        };
        format!("{}{limit}", panel.to_lowercase())
    }

    /// Title and text of the notification. Without a text if nobody knows when the
    /// limit resets.
    fn alert(
        self,
        panel: &str,
        percent: u32,
        reset_after_seconds: Option<i64>,
        in_korean: bool,
    ) -> (String, Option<String>) {
        let limit = match (self, in_korean) {
            (Limit::FiveHour, true) => "5시간",
            (Limit::Weekly, true) => "주간",
            (Limit::FiveHour, false) => "5-hour",
            (Limit::Weekly, false) => "weekly",
        };
        let title = if in_korean {
            format!("{panel} {limit} 한도 {percent}% 사용")
        } else {
            format!("{panel} {limit} limit: {percent}% used")
        };
        let text = reset_after_seconds.map(|seconds| {
            let minutes = seconds.max(0) / 60;
            let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
            match (days, hours, in_korean) {
                (0, 0, true) => format!("{minutes}분 뒤에 리셋됩니다."),
                (0, _, true) => format!("{hours}시간 {minutes}분 뒤에 리셋됩니다."),
                (_, _, true) => format!("{days}일 {hours}시간 뒤에 리셋됩니다."),
                (0, 0, false) => format!("Resets in {minutes}m."),
                (0, _, false) => format!("Resets in {hours}h {minutes}m."),
                (_, _, false) => format!("Resets in {days}d {hours}h."),
            }
        });
        (title, text)
    }
}

async fn fetch_claude_cookie(
    settings: &PublicSettings,
) -> Result<claude::ClaudeUsage, claude::ClaudeError> {
    let Some(sk) = settings
        .claude_session_key
        .as_ref()
        .filter(|s| !s.is_empty())
    else {
        // No web login yet — surface the LOGIN button.
        return Err(claude::ClaudeError::SessionExpired);
    };
    claude::fetch_usage_with_cookie(
        settings.fetch_timeout_ms,
        settings.fetch_retries,
        sk,
        settings.cached_org_uuid.clone(),
    )
    .await
}

/// Whether the claude.ai web login may be shown in place of a failed Claude
/// Code login. Different accounts have different limits, so only the same
/// account qualifies — or any, when no Claude Code login exists at all.
fn web_login_may_stand_in(
    wanted_org: Option<&str>,
    web_org: Option<&str>,
    uses_cli_login: bool,
) -> bool {
    match wanted_org {
        Some(wanted) => web_org == Some(wanted),
        None => !uses_cli_login,
    }
}

/// The same with the source chosen in the settings, for a web login of `web_org`.
fn accepts_web_login(
    settings: &PublicSettings,
    accounts: &Accounts,
    web_org: Option<&str>,
) -> bool {
    settings.claude_source == "auto"
        && web_login_may_stand_in(accounts.claude_org.as_deref(), web_org, accounts.uses_cli_login)
        // The web login doesn't tell which member of a team it is.
        && accounts.claude_login.as_ref().is_none_or(|login| login.is_personal())
}

/// Take a new reading of the Claude account and keep it. Returns the account it
/// belongs to.
async fn read_claude(
    app: &tauri::AppHandle,
    state: &AppState,
    settings: &PublicSettings,
    accounts: &Accounts,
    now: bool,
) -> Result<String, claude::ClaudeError> {
    if settings.claude_source == "cookie" {
        return read_claude_web(app, state, settings, None, now).await;
    }
    let result = read_claude_cli(state, settings, accounts, now).await;
    if result.is_ok()
        || !has_web_login(settings)
        || !accepts_web_login(settings, accounts, accounts.web_org.as_deref())
    {
        return result;
    }
    let stands_in_for = accounts.uses_cli_login.then(|| accounts.claude_key.clone());
    let web = read_claude_web(app, state, settings, stands_in_for, now).await;
    // With a CLI login, its error is the one the user can act on.
    if web.is_err() && accounts.claude_login.is_some() {
        return result;
    }
    web
}

async fn read_claude_cli(
    state: &AppState,
    settings: &PublicSettings,
    accounts: &Accounts,
    now: bool,
) -> Result<String, claude::ClaudeError> {
    let account = accounts.claude_key.clone();
    // Orca reads the same limits. Two programs asking for them would use up the
    // few calls an hour twice as fast.
    if accounts.orca_is_open {
        if let Some(answer) = ask_orca(state, accounts, now).await {
            return answer.map(|()| account);
        }
    }
    let login = accounts.claude_login.as_ref().ok_or(claude::ClaudeError::NotConfigured)?;
    let read = claude::fetch_usage(login, settings.fetch_timeout_ms, settings.fetch_retries);
    let endpoint = format!("cli:{account}");
    let usage = unless_refused(state, &endpoint, &login.access_token, now, read).await?;
    state.keep_claude_reading(&account, usage, Utc::now());
    Ok(account)
}

/// Take over Orca's reading. `None`: it has no fresh one, but isn't refused
/// either, so the widget has to ask Anthropic itself.
async fn ask_orca(
    state: &AppState,
    accounts: &Accounts,
    now: bool,
) -> Option<Result<(), claude::ClaudeError>> {
    let account = &accounts.claude_key;
    let still_valid = |answer: &&OrcaAnswer| {
        answer.account == *account
            && answer.at.elapsed() < ORCA_INTERVAL
            && answer.refused_until.is_none_or(|until| until > Utc::now())
    };
    let known = state.orca_answer.lock().ok()?.as_ref().filter(still_valid).map(|a| a.refused_until);
    let refused_until = match known {
        Some(refused_until) if !now => refused_until,
        _ => {
            let limits = orca::claude_limits(accounts.orca_claude_id.as_deref()).await;
            let refused_until = limits.as_ref().and_then(|limits| limits.refused_until);
            if let Some((usage, taken_at)) = limits.and_then(|limits| limits.reading) {
                state.keep_claude_reading(account, usage, taken_at);
            }
            *state.orca_answer.lock().ok()? =
                Some(OrcaAnswer { account: account.clone(), at: Instant::now(), refused_until });
            refused_until
        }
    };
    if state.claude_cache.lock().ok()?.is_fresh(account, Utc::now()) {
        return Some(Ok(()));
    }
    let left = (refused_until? - Utc::now()).to_std().ok()?;
    Some(Err(claude::ClaudeError::RateLimited(left)))
}

/// `stands_in_for`: the account to keep the reading for, if not the web login's
/// own.
async fn read_claude_web(
    app: &tauri::AppHandle,
    state: &AppState,
    settings: &PublicSettings,
    stands_in_for: Option<String>,
    now: bool,
) -> Result<String, claude::ClaudeError> {
    let endpoint = format!("web:{}", settings.cached_org_uuid.as_deref().unwrap_or_default());
    let login = settings.claude_session_key.as_deref().unwrap_or_default();
    let usage =
        unless_refused(state, &endpoint, login, now, fetch_claude_cookie(settings)).await?;
    persist_org_uuid(app, login, &usage.org_uuid);
    let account = stands_in_for.unwrap_or_else(|| usage.org_uuid.clone());
    state.keep_claude_reading(&account, usage, Utc::now());
    Ok(account)
}

/// Call an endpoint, or leave it alone if it refused lately or, unless the user
/// asks for it `now`, didn't accept the login. See [`claude_cache`].
async fn unless_refused(
    state: &AppState,
    endpoint: &str,
    login: &str,
    now: bool,
    call: impl std::future::Future<Output = Result<claude::ClaudeUsage, claude::ClaudeError>>,
) -> Result<claude::ClaudeUsage, claude::ClaudeError> {
    if let Ok(cache) = state.claude_cache.lock() {
        if !now && cache.is_login_rejected(login, Utc::now()) {
            return Err(claude::ClaudeError::SessionExpired);
        }
        if let Some(left) = cache.pause(endpoint, Utc::now()) {
            return Err(claude::ClaudeError::RateLimited(left));
        }
    }
    let result = call.await;
    if let Ok(mut cache) = state.claude_cache.lock() {
        match &result {
            Ok(_) => cache.answered(endpoint, Utc::now()),
            Err(claude::ClaudeError::RateLimited(asked)) => {
                let pause = cache.refused(endpoint, *asked, Utc::now());
                return Err(claude::ClaudeError::RateLimited(pause));
            }
            Err(claude::ClaudeError::SessionExpired) => cache.reject_login(login, Utc::now()),
            Err(_) => {}
        }
    }
    result
}

/// Remember which org the web login belongs to.
fn persist_org_uuid(app: &tauri::AppHandle, login: &str, uuid: &str) {
    let Some(state) = app.try_state::<AppState>() else { return; };
    let mut should_save = false;
    let snapshot = {
        let mut guard = match state.settings.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        // The user may have signed in to another account, or out, meanwhile.
        if guard.claude_session_key.as_deref() == Some(login)
            && guard.cached_org_uuid.as_deref() != Some(uuid)
        {
            guard.cached_org_uuid = Some(uuid.to_string());
            should_save = true;
        }
        guard.clone()
    };
    if should_save {
        save_to_disk(&state.settings_path, &snapshot);
    }
}

fn clamp_u64(v: u64, min: u64, max: u64) -> u64 {
    v.clamp(min, max)
}

use widget_core::{normalize_display_mode, sanitize_thresholds_with_default};

fn sanitize(mut s: PublicSettings) -> PublicSettings {
    s.refresh_interval_ms = clamp_u64(s.refresh_interval_ms, 10_000, 10 * 60 * 1000);
    s.fetch_timeout_ms = clamp_u64(s.fetch_timeout_ms, 2_000, 60_000);
    s.fetch_retries = s.fetch_retries.min(5);
    s.display_mode = normalize_display_mode(&s.display_mode);
    s.usage_alert_thresholds = sanitize_thresholds_with_default(s.usage_alert_thresholds);
    if !s.ui_scale.is_finite() {
        s.ui_scale = 1.0;
    }
    s.ui_scale = s.ui_scale.clamp(0.7, 1.5);
    s.language = match s.language.as_str() {
        "ko" => "ko".into(),
        _ => "en".into(),
    };
    s.claude_source = match s.claude_source.as_str() {
        "oauth" => "oauth".into(),
        "cookie" => "cookie".into(),
        _ => "auto".into(),
    };
    s.hidden.retain(|part| PARTS.contains(&part.as_str()));
    s.hidden.sort();
    s.hidden.dedup();
    s.pc_users = s.pc_users.min(5);
    if !s.show_claude && !s.show_codex && !s.show_gemini && !s.show_pc {
        s.show_claude = true;
    }
    s
}

fn merge_partial(current: &PublicSettings, partial: &serde_json::Value) -> PublicSettings {
    let mut next = current.clone();
    if let Some(o) = partial.as_object() {
        if let Some(v) = o.get("displayMode").and_then(|x| x.as_str()) { next.display_mode = v.to_string(); }
        if let Some(v) = o.get("showClaude").and_then(|x| x.as_bool()) { next.show_claude = v; }
        if let Some(v) = o.get("showCodex").and_then(|x| x.as_bool()) { next.show_codex = v; }
        if let Some(v) = o.get("showGemini").and_then(|x| x.as_bool()) { next.show_gemini = v; }
        if let Some(v) = o.get("showPc").and_then(|x| x.as_bool()) { next.show_pc = v; }
        if let Some(v) = o.get("pcUsers").and_then(|x| x.as_u64()) { next.pc_users = v as u32; }
        if let Some(parts) = o.get("hidden").and_then(|x| x.as_array()) {
            next.hidden = parts.iter().filter_map(|part| part.as_str().map(String::from)).collect();
        }
        if let Some(v) = o.get("uiScale").and_then(|x| x.as_f64()) { next.ui_scale = v as f32; }
        if let Some(v) = o.get("enableUsageAlerts").and_then(|x| x.as_bool()) { next.enable_usage_alerts = v; }
        if let Some(v) = o.get("refreshIntervalMs").and_then(|x| x.as_u64()) { next.refresh_interval_ms = v; }
        if let Some(v) = o.get("openOnStartup").and_then(|x| x.as_bool()) { next.open_on_startup = v; }
        if let Some(v) = o.get("alwaysOnTop").and_then(|x| x.as_bool()) { next.always_on_top = v; }
        if let Some(v) = o.get("language").and_then(|x| x.as_str()) { next.language = v.to_string(); }
        if let Some(v) = o.get("claudeSource").and_then(|x| x.as_str()) { next.claude_source = v.to_string(); }
        if let Some(arr) = o.get("usageAlertThresholds").and_then(|x| x.as_array()) {
            next.usage_alert_thresholds = arr.iter().filter_map(|n| n.as_u64().map(|x| x as u32)).collect();
        }
    }
    sanitize(next)
}

/// Whether a panel now needs numbers that weren't read before.
fn needs_reading(previous: &PublicSettings, next: &PublicSettings) -> bool {
    (next.show_claude && !previous.show_claude)
        || (next.show_codex && !previous.show_codex)
        || (next.show_gemini && !previous.show_gemini)
        || next.claude_source != previous.claude_source
}

// ---- Commands ----

#[tauri::command]
async fn get_initial_state(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Result<WidgetState, String> {
    let _one_at_a_time = state.refresh_lock.lock().await;
    let s = state.settings.lock().map_err(|e| e.to_string())?.clone();
    Ok(build_widget_state(&app, &s, false).await)
}

/// `None`: there is no PC strip.
fn read_pc(app: &tauri::AppHandle) -> Option<pc::Pc> {
    let may_read = app.state::<AppState>().settings.lock().is_ok_and(|s| s.consent_accepted);
    may_read.then(pc::read).flatten()
}

#[tauri::command]
async fn get_pc(app: tauri::AppHandle) -> Option<pc::Pc> {
    read_pc(&app)
}

#[tauri::command]
async fn get_settings(state: tauri::State<'_, AppState>) -> Result<SettingsView, String> {
    state.settings.lock().map(|s| for_renderer(&s)).map_err(|e| e.to_string())
}

/// The settings as the pages see them.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    #[serde(flatten)]
    settings: PublicSettings,
    has_web_login: bool,
}

/// The pages never need the session key.
fn for_renderer(settings: &PublicSettings) -> SettingsView {
    SettingsView {
        has_web_login: has_web_login(settings),
        settings: PublicSettings { claude_session_key: None, ..settings.clone() },
    }
}

/// Both windows show the settings.
fn publish_settings(app: &tauri::AppHandle, settings: &PublicSettings) -> SettingsView {
    let view = for_renderer(settings);
    let _ = app.emit("settings", &view);
    view
}

#[tauri::command]
async fn update_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    partial: serde_json::Value,
) -> Result<SettingsView, String> {
    let (previous, next) = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let next = merge_partial(&guard, &partial);
        (std::mem::replace(&mut *guard, next.clone()), next)
    };
    save_to_disk(&state.settings_path, &next);
    if previous.open_on_startup != next.open_on_startup {
        sync_autostart(&app, next.open_on_startup);
    }
    if previous.always_on_top != next.always_on_top {
        window::set_always_on_top(&app, next.always_on_top);
    }
    if previous.language != next.language {
        window::update_language(&app);
    }
    window::fit_width(&app, &previous, &next);
    if needs_reading(&previous, &next) {
        refresh_in_background(&app, false);
    }
    Ok(publish_settings(&app, &next))
}

#[tauri::command]
async fn accept_consent(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    show_claude: bool,
    show_codex: bool,
) -> Result<SettingsView, String> {
    let (previous, snapshot) = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        let previous = guard.clone();
        guard.consent_accepted = true;
        guard.show_claude = show_claude;
        guard.show_codex = show_codex;
        if !guard.show_claude && !guard.show_codex {
            guard.show_claude = true;
        }
        (previous, guard.clone())
    };
    save_to_disk(&state.settings_path, &snapshot);
    window::fit_width(&app, &previous, &snapshot);
    refresh_in_background(&app, false);
    Ok(publish_settings(&app, &snapshot))
}

#[tauri::command]
async fn claude_login(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("claude_login") {
        existing.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    let url: Url = "https://claude.ai/login"
        .parse()
        .map_err(|e: url::ParseError| e.to_string())?;
    WebviewWindowBuilder::new(&app, "claude_login", WebviewUrl::External(url))
        .title("Claude Login")
        .inner_size(900.0, 720.0)
        // Start signed out: a leftover claude.ai session would be picked up at
        // once, with no chance to choose another account.
        .incognito(true)
        .build()
        .map_err(|e| e.to_string())?;

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        poll_claude_session_cookie(app_handle).await;
    });
    Ok(())
}

async fn poll_claude_session_cookie(app: tauri::AppHandle) {
    let claude_url: Url = match "https://claude.ai".parse() {
        Ok(u) => u,
        Err(_) => return,
    };
    // Until the window is closed: waiting for a mailed code can take a while.
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(window) = app.get_webview_window("claude_login") else {
            break;
        };
        let Ok(cookies) = window.cookies_for_url(claude_url.clone()) else {
            continue;
        };
        let Some(session_key) = cookies
            .iter()
            .find(|c| c.name() == "sessionKey")
            .map(|c| c.value().to_string())
        else {
            continue;
        };
        if session_key.is_empty() {
            continue;
        }

        let resolved_org = claude::resolve_org_with_cookie(15_000, &session_key)
            .await
            .ok();

        if let Some(state) = app.try_state::<AppState>() {
            let snapshot = {
                let mut guard = match state.settings.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                guard.claude_session_key = Some(session_key);
                // Unresolved: clear, so the previous account's org isn't reused.
                let (uuid, name) = resolved_org.unzip();
                guard.cached_org_uuid = uuid;
                guard.claude_account_label = name.flatten();
                guard.clone()
            };
            save_to_disk(&state.settings_path, &snapshot);
            publish_settings(&app, &snapshot);
        };

        let _ = window.close();
        let _ = refresh(&app, false).await;
        break;
    }
}

#[tauri::command]
async fn claude_logout(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    let mut org = None;
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard.claude_session_key = None;
        std::mem::swap(&mut org, &mut guard.cached_org_uuid);
        guard.claude_account_label = None;
        guard.clone()
    };
    save_to_disk(&state.settings_path, &snapshot);
    publish_settings(&app, &snapshot);
    if let (Ok(mut cache), Some(org)) = (state.claude_cache.lock(), org) {
        cache.forget(&org, Utc::now());
    }
    refresh(&app, false).await?;
    Ok(true)
}

fn flush_settings(state: &AppState) {
    if state.settings_dirty.swap(false, Ordering::Relaxed) {
        if let Ok(settings) = state.settings.lock() {
            save_to_disk(&state.settings_path, &settings);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be the first plugin. A second copy (e.g. shortcut + autostart)
        // just surfaces the running one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let settings_path = app
                .path()
                .app_config_dir()
                .expect("app_config_dir")
                .join("settings.json");
            let mut loaded = load_from_disk(&settings_path);
            if let Some(starts) = starts_at_logon(app.handle()) {
                loaded.open_on_startup = starts;
            }
            let claude_cache = ClaudeCache::load(settings_path.with_file_name("claude-usage.json"));

            window::restore(app.handle(), &loaded);
            sync_autostart(app.handle(), loaded.open_on_startup);

            app.manage(AppState {
                settings: Mutex::new(loaded),
                settings_path,
                settings_dirty: AtomicBool::new(false),
                alert_state: Mutex::new(UsageAlertState::default()),
                last_codex_good: Mutex::new(None),
                claude_cache: Mutex::new(claude_cache),
                orca: Mutex::new(orca::Selection::default()),
                orca_answer: Mutex::new(None),
                refresh_lock: tokio::sync::Mutex::new(()),
            });
            window::create_tray(app.handle())?;

            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let interval_ms = app_handle
                        .state::<AppState>()
                        .settings
                        .lock()
                        .map(|s| s.refresh_interval_ms)
                        .unwrap_or(60_000);
                    tokio::time::sleep(Duration::from_millis(interval_ms)).await;
                    let _ = refresh(&app_handle, false).await;
                }
            });

            let pc_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut last = None;
                loop {
                    tokio::time::sleep(PC_INTERVAL).await;
                    let pc = read_pc(&pc_handle);
                    if pc != last {
                        let _ = pc_handle.emit("pc", &pc);
                        last = pc;
                    }
                }
            });

            // Follow account switches in Orca, `claude` and `codex` right away
            // instead of at the next interval.
            let watcher_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = watcher_handle.state::<AppState>();
                let fingerprint = || {
                    let settings = state.settings.lock().ok()?.clone();
                    settings
                        .consent_accepted
                        .then(|| resolve_accounts(&state, &settings).fingerprint())
                };
                let mut last = fingerprint();
                loop {
                    tokio::time::sleep(WATCH_INTERVAL).await;
                    flush_settings(&state);
                    if fingerprint() == last {
                        continue;
                    }
                    // Let the CLI finish writing before reading credentials.
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    last = fingerprint();
                    let _ = refresh(&watcher_handle, false).await;
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" { return; }
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Only "Quit" ends the widget.
                api.prevent_close();
                tauri::async_runtime::spawn(window::hide_widget(window.app_handle().clone()));
                return;
            }
            let Some(state) = window.app_handle().try_state::<AppState>() else { return };
            let Ok(mut settings) = state.settings.lock() else { return };
            match event {
                // Windows parks minimized windows at -32000.
                WindowEvent::Moved(pos) if pos.x > -32000 => {
                    settings.x = pos.x;
                    settings.y = pos.y;
                }
                WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                    settings.width = Some(size.width);
                    settings.height = Some(size.height);
                }
                _ => return,
            }
            state.settings_dirty.store(true, Ordering::Relaxed);
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            get_pc,
            get_settings,
            update_settings,
            accept_consent,
            claude_login,
            claude_logout,
            window::fit_height,
            window::open_settings,
            window::show_menu,
            window::hide_widget,
            window::quit,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_announce_the_highest_new_threshold_once() {
        let mut slot = WindowAlertSlot::default();
        let limits = [30, 60, 90];
        assert_eq!(check_thresholds(&mut slot, Some(97.0), &limits), Some(90));
        assert_eq!(check_thresholds(&mut slot, Some(98.0), &limits), None);
        assert_eq!(check_thresholds(&mut slot, None, &limits), None);
        // Window reset: thresholds count again.
        assert_eq!(check_thresholds(&mut slot, Some(2.0), &limits), None);
        assert_eq!(check_thresholds(&mut slot, Some(31.0), &limits), Some(30));
    }

    #[test]
    fn alerts_start_over_for_another_account() {
        let mut alerts = AccountAlerts::default();
        let slot = &mut alerts.for_account("a").primary;
        assert_eq!(check_thresholds(slot, Some(40.0), &[30]), Some(30));
        let slot = &mut alerts.for_account("a").primary;
        assert_eq!(check_thresholds(slot, Some(41.0), &[30]), None);
        let slot = &mut alerts.for_account("b").primary;
        assert_eq!(check_thresholds(slot, Some(41.0), &[30]), Some(30));
    }

    #[test]
    fn alerts_say_which_limit_and_when_it_ends() {
        let alert = |limit: Limit, reset, in_korean| {
            let (title, text) = limit.alert("Claude", 80, reset, in_korean);
            text.map_or(title.clone(), |text| format!("{title} | {text}"))
        };
        assert_eq!(
            alert(Limit::Weekly, Some(526_000), false),
            "Claude weekly limit: 80% used | Resets in 6d 2h."
        );
        assert_eq!(
            alert(Limit::FiveHour, Some(7_500), true),
            "Claude 5시간 한도 80% 사용 | 2시간 5분 뒤에 리셋됩니다."
        );
        assert_eq!(alert(Limit::FiveHour, None, false), "Claude 5-hour limit: 80% used");
        for panel in ["Claude", "Codex"] {
            for limit in [Limit::FiveHour, Limit::Weekly] {
                assert!(PARTS.contains(&limit.part(panel).as_str()));
            }
        }
    }

    #[test]
    fn settings_are_kept_usable() {
        let change = |partial| merge_partial(&PublicSettings::default(), &partial);
        let next = change(serde_json::json!({
            "hidden": ["reset", "pcGpu", "reset", "nonsense"], "pcUsers": 99, "alwaysOnTop": false
        }));
        assert_eq!(next.hidden, ["pcGpu", "reset"]);
        assert_eq!((next.pc_users, next.always_on_top), (5, false));
        // The PC strip alone will do, but something has to be left.
        let only_pc = serde_json::json!({ "showClaude": false, "showCodex": false });
        assert!(!change(only_pc.clone()).show_claude);
        let mut nothing = only_pc;
        nothing["showPc"] = false.into();
        assert!(change(nothing).show_claude);
    }

    #[test]
    fn cache_is_only_served_to_the_account_it_was_read_for() {
        let slot = Mutex::new(None);
        store_cache(&slot, "a", 1);
        assert_eq!(read_cache(&slot, "a").map(|(v, _)| v), Some(1));
        assert!(read_cache(&slot, "b").is_none());
    }

    #[test]
    fn cached_windows_age_and_expire() {
        let later = |used_percent, reset_after_seconds, seconds| {
            let window = WindowSlice { used_percent, reset_after_seconds };
            let aged = window.aged(Duration::from_secs(seconds));
            (aged.used_percent, aged.reset_after_seconds)
        };
        assert_eq!(later(Some(97.0), Some(600), 100), (Some(97.0), Some(500)));
        assert_eq!(later(Some(97.0), Some(600), 600), (None, Some(0)));
        // A limit the plan doesn't have stays absent.
        assert_eq!(later(None, None, 600), (None, None));
        assert_eq!(later(Some(3.0), None, 600), (Some(3.0), None));
    }

    #[test]
    fn web_login_stands_in_only_for_the_same_account() {
        assert!(web_login_may_stand_in(Some("a"), Some("a"), true));
        assert!(!web_login_may_stand_in(Some("a"), Some("b"), true));
        assert!(!web_login_may_stand_in(Some("a"), None, false));
        // No CLI login at all: the web login is the only account there is.
        assert!(web_login_may_stand_in(None, Some("b"), false));
        assert!(!web_login_may_stand_in(None, Some("b"), true));
    }
}
