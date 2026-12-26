mod claude;
mod claude_cache;
mod codex;
mod gemini;
mod meter;
mod orca;
mod pc;
mod update;
mod widget_core;
mod window;

use chrono::{DateTime, Utc};
use claude_cache::ClaudeCache;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long an old reading may stand in when no newer one can be had. Longer than
/// a rate limit lasts.
const LAST_GOOD_TTL: Duration = Duration::from_secs(3 * 60 * 60);
const WATCH_INTERVAL: Duration = Duration::from_secs(5);
/// How often the PC's load is measured.
const PC_INTERVAL: Duration = Duration::from_secs(5);
/// Orca doesn't renew a reading younger than this, so there is no news sooner.
const ORCA_INTERVAL: Duration = Duration::from_secs(5 * 60);
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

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

const USER_AGENT: &str = concat!("FuelLight/", env!("CARGO_PKG_VERSION"), " (Tauri)");

/// One client for the whole process: building one loads the OS trust store, and
/// sharing it keeps connections alive between refreshes.
pub(crate) fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

/// Why a request brought no numbers. The page has the words for it in both languages.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "detail")]
pub(crate) enum Failure {
    /// Minutes until the next try.
    RateLimited(u64),
    TimedOut,
    Offline,
    /// What the server answered instead: an HTTP status.
    Status(u16),
    Other(String),
}

impl From<reqwest::Error> for Failure {
    fn from(error: reqwest::Error) -> Failure {
        if error.is_timeout() {
            Failure::TimedOut
        } else if error.is_connect() {
            Failure::Offline
        } else {
            Failure::Other(error.to_string())
        }
    }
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
    primary: WindowSlice,
    secondary: WindowSlice,
    error: Option<Failure>,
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
    error: Option<Failure>,
    is_cached: bool,
    /// Age of a cached reading.
    age_seconds: Option<u64>,
    account_email: Option<String>,
    plan: Option<String>,
}

/// `None`: the panel is switched off, so it isn't read.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct WidgetState {
    codex: Option<CodexState>,
    claude: Option<ClaudeState>,
    gemini: Option<GeminiState>,
}

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
struct GeminiState {
    is_configured: bool,
    needs_login: bool,
    quotas: Vec<gemini::GeminiQuotaEntry>,
    error: Option<Failure>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PublicSettings {
    display_mode: String,
    show_claude: bool,
    show_codex: bool,
    #[serde(default = "default_show_gemini")]
    show_gemini: bool,
    /// How busy the PC is, see [`pc`].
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
    /// Which Claude account feeds the panel: "auto" (the account selected in
    /// Orca, else Claude Code's own login) or "oauth" (always Claude Code's own
    /// login).
    #[serde(default = "default_claude_source")]
    claude_source: String,
    /// See [`update`].
    #[serde(default = "default_check_updates")]
    check_updates: bool,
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

fn default_check_updates() -> bool {
    true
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
            refresh_interval_ms: 60_000,
            open_on_startup: true,
            always_on_top: true,
            fetch_timeout_ms: 8_000,
            fetch_retries: 2,
            x: 40,
            y: 40,
            width: None,
            height: None,
            claude_source: default_claude_source(),
            check_updates: true,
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
    last_codex_good: Mutex<Option<Cached<codex::CodexUsage>>>,
    claude_cache: Mutex<ClaudeCache>,
    /// Last account selection successfully read from Orca.
    orca: Mutex<orca::Selection>,
    orca_answer: Mutex<Option<OrcaAnswer>>,
    /// One refresh at a time, so a slow one can't overwrite a newer account's
    /// numbers.
    refresh_lock: tokio::sync::Mutex<()>,
    /// How busy the PC was last.
    pc: tokio::sync::watch::Sender<Option<pc::Load>>,
    /// Asks for the PC's load at once.
    pc_wanted: mpsc::Sender<()>,
    updates: update::Updates,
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

fn load_from_disk(path: &PathBuf) -> PublicSettings {
    let saved = std::fs::read_to_string(path).ok();
    sanitize(saved.and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default())
}

fn save_to_disk(path: &Path, settings: &PublicSettings) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = write_whole(path, &json);
    }
}

/// A reader, or the next start after a power cut, finds the old text or the new one,
/// never an empty file.
fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock();
    let draft = path.with_extension("tmp");
    let mut file = std::fs::File::create(&draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&draft, path).or_else(|_| {
        // Another program holds the file and allows no more than writing to it.
        let _ = std::fs::remove_file(&draft);
        std::fs::write(path, text)
    })
}

/// The accounts the panels should show right now.
struct Accounts {
    /// Whose Claude limits these are; empty while unknown.
    claude_key: String,
    claude_login: Option<claude::Login>,
    /// Name of the account when there is no login to take it from.
    fallback_label: Option<String>,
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
    let follows_orca = settings.claude_source == "auto";
    let selected = selection.claude.filter(|_| follows_orca);
    let login = claude::resolve_login(selected.as_ref());
    let is_known = login.is_some() || selected.is_some();
    let claude_key = match (&login, &selected) {
        (Some(login), _) => login.account_key(),
        (None, Some(account)) => {
            claude::account_key(account.organization_uuid.as_deref(), account.email.as_deref())
        }
        (None, None) => String::new(),
    };
    Accounts {
        claude_key,
        orca_is_open: selection.orca_is_open && follows_orca && is_known,
        orca_claude_id: selected.as_ref().map(|a| a.id.clone()),
        fallback_label: selected.and_then(|account| account.email),
        claude_login: login,
        codex_home,
    }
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
        return WidgetState { codex: None, claude: None, gemini: None };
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
            Some(fetch_claude_panel(&state, settings, &accounts, now).await)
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
    WidgetState { codex, claude, gemini }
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
    let mut panel = CodexState { is_configured: true, ..CodexState::default() };
    let usage = match result {
        Ok(usage) => {
            store_cache(&state.last_codex_good, &key, usage.clone());
            Some(usage)
        }
        Err(codex::CodexError::NotConfigured) => {
            panel.is_configured = false;
            None
        }
        Err(codex::CodexError::SessionExpired) => {
            panel.needs_login = true;
            None
        }
        Err(codex::CodexError::Failed(failure)) => {
            panel.error = Some(failure);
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
        panel.plan = usage.plan;
        panel.primary = usage.primary;
        panel.secondary = usage.secondary;
        panel.account_email = usage.account_email;
    }
    panel
}

async fn fetch_claude_panel(
    state: &AppState,
    settings: &PublicSettings,
    accounts: &Accounts,
    now: bool,
) -> ClaudeState {
    let account = &accounts.claude_key;
    let is_fresh = || {
        let cache = state.claude_cache.lock();
        cache.is_ok_and(|cache| cache.is_fresh(account, Utc::now()))
    };
    let mut error = None;
    if now || !is_fresh() {
        error = read_claude(state, settings, accounts, now).await.err();
    }

    let mut panel = ClaudeState {
        is_configured: true,
        account_label: accounts.claude_label(),
        error: error.as_ref().and_then(claude::ClaudeError::failure),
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
    let last = state.claude_cache.lock().ok().and_then(|cache| cache.reading(account, Utc::now()));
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
    quotas: Result<Vec<gemini::GeminiQuotaEntry>, gemini::GeminiError>,
) -> GeminiState {
    let mut panel = GeminiState { is_configured: true, ..GeminiState::default() };
    match quotas {
        Ok(quotas) => panel.quotas = quotas,
        Err(gemini::GeminiError::NotConfigured) => panel.is_configured = false,
        Err(gemini::GeminiError::SessionExpired) => panel.needs_login = true,
        Err(gemini::GeminiError::Failed(failure)) => panel.error = Some(failure),
    }
    panel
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
    let _ = app.emit("widget-state", widget_state);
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

/// Take a new reading of the Claude account and keep it.
async fn read_claude(
    state: &AppState,
    settings: &PublicSettings,
    accounts: &Accounts,
    now: bool,
) -> Result<(), claude::ClaudeError> {
    let account = &accounts.claude_key;
    // Orca reads the same limits. Two programs asking for them would use up the
    // few calls an hour twice as fast.
    if accounts.orca_is_open {
        if let Some(answer) = ask_orca(state, accounts, now).await {
            return answer;
        }
    }
    let login = accounts.claude_login.as_ref().ok_or(claude::ClaudeError::NotConfigured)?;
    let read = claude::fetch_usage(login, settings.fetch_timeout_ms, settings.fetch_retries);
    let usage = unless_refused(state, account, &login.access_token, now, read).await?;
    state.keep_claude_reading(account, usage, Utc::now());
    Ok(())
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

/// Ask for the limits, or leave the server alone if it refused lately or, unless the
/// user asks for them `now`, didn't accept the login. See [`claude_cache`].
async fn unless_refused(
    state: &AppState,
    account: &str,
    login: &str,
    now: bool,
    call: impl std::future::Future<Output = Result<claude::ClaudeUsage, claude::ClaudeError>>,
) -> Result<claude::ClaudeUsage, claude::ClaudeError> {
    if let Ok(cache) = state.claude_cache.lock() {
        if !now && cache.is_login_rejected(login, Utc::now()) {
            return Err(claude::ClaudeError::SessionExpired);
        }
        if let Some(left) = cache.pause(account, Utc::now()) {
            return Err(claude::ClaudeError::RateLimited(left));
        }
    }
    let result = call.await;
    if let Ok(mut cache) = state.claude_cache.lock() {
        match &result {
            Ok(_) => cache.answered(account, Utc::now()),
            Err(claude::ClaudeError::RateLimited(asked)) => {
                let pause = cache.refused(account, *asked, Utc::now());
                return Err(claude::ClaudeError::RateLimited(pause));
            }
            Err(claude::ClaudeError::SessionExpired) => cache.reject_login(login, Utc::now()),
            Err(_) => {}
        }
    }
    result
}

fn clamp_u64(v: u64, min: u64, max: u64) -> u64 {
    v.clamp(min, max)
}

use widget_core::normalize_display_mode;

fn sanitize(mut s: PublicSettings) -> PublicSettings {
    s.refresh_interval_ms = clamp_u64(s.refresh_interval_ms, 10_000, 10 * 60 * 1000);
    s.fetch_timeout_ms = clamp_u64(s.fetch_timeout_ms, 2_000, 60_000);
    s.fetch_retries = s.fetch_retries.min(5);
    s.display_mode = normalize_display_mode(&s.display_mode);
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
        if let Some(v) = o.get("refreshIntervalMs").and_then(|x| x.as_u64()) { next.refresh_interval_ms = v; }
        if let Some(v) = o.get("openOnStartup").and_then(|x| x.as_bool()) { next.open_on_startup = v; }
        if let Some(v) = o.get("alwaysOnTop").and_then(|x| x.as_bool()) { next.always_on_top = v; }
        if let Some(v) = o.get("language").and_then(|x| x.as_str()) { next.language = v.to_string(); }
        if let Some(v) = o.get("claudeSource").and_then(|x| x.as_str()) { next.claude_source = v.to_string(); }
        if let Some(v) = o.get("checkUpdates").and_then(|x| x.as_bool()) { next.check_updates = v; }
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

/// Measures the PC while somebody can see it, on a thread of its own: a busy Windows takes
/// its time to answer.
fn follow_pc(app: tauri::AppHandle, wanted: mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        let mut reader = pc::Reader::default();
        loop {
            let settings = settings(&app);
            if settings.consent_accepted && settings.show_pc && window::is_visible(&app) {
                let load = reader.read();
                let _ = app.emit("pc", &load);
                app.state::<AppState>().pc.send_replace(load);
            }
            if wanted.recv_timeout(PC_INTERVAL) == Err(mpsc::RecvTimeoutError::Disconnected) {
                return;
            }
        }
    });
}

#[tauri::command]
async fn get_pc(state: tauri::State<'_, AppState>) -> Result<Option<pc::Load>, String> {
    let mut load = state.pc.subscribe();
    if state.settings.lock().is_ok_and(|s| s.consent_accepted && s.show_pc) {
        // The first reading takes a moment.
        let first = load.wait_for(Option::is_some);
        let _ = tokio::time::timeout(Duration::from_secs(2), first).await;
    }
    let load = load.borrow().clone();
    Ok(load)
}

/// Without it there is no choice of Claude accounts.
#[tauri::command]
async fn has_orca() -> bool {
    orca::is_installed()
}

#[tauri::command]
async fn get_settings(state: tauri::State<'_, AppState>) -> Result<PublicSettings, String> {
    state.settings.lock().map(|s| s.clone()).map_err(|e| e.to_string())
}

/// Both windows show the settings.
fn publish_settings(app: &tauri::AppHandle, settings: PublicSettings) -> PublicSettings {
    let _ = app.emit("settings", &settings);
    settings
}

#[tauri::command]
async fn update_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    partial: serde_json::Value,
) -> Result<PublicSettings, String> {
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
    if next.show_pc && !previous.show_pc {
        let _ = state.pc_wanted.send(());
    }
    if next.check_updates != previous.check_updates {
        update::settings_changed(&app);
    }
    if needs_reading(&previous, &next) {
        refresh_in_background(&app, false);
    }
    Ok(publish_settings(&app, next))
}

#[tauri::command]
async fn accept_consent(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    show_claude: bool,
    show_codex: bool,
) -> Result<PublicSettings, String> {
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
    sync_autostart(&app, snapshot.open_on_startup);
    window::fit_width(&app, &previous, &snapshot);
    let _ = state.pc_wanted.send(());
    update::settings_changed(&app);
    refresh_in_background(&app, false);
    Ok(publish_settings(&app, snapshot))
}

/// Up to v0.2.1 one could sign in to claude.ai in the widget. Delete what that left
/// behind: the session in the settings, and the first versions' browser data.
fn forget_claude_ai(app: tauri::AppHandle) {
    let path = app.state::<AppState>().settings_path.clone();
    let saved = std::fs::read_to_string(&path).unwrap_or_default();
    if !saved.contains("\"claudeSessionKey\"") {
        return;
    }
    tauri::async_runtime::spawn(async move {
        // The widget itself keeps nothing there.
        let cleared = app.get_webview_window("main").map(|window| window.clear_all_browsing_data());
        if matches!(cleared, Some(Ok(()))) {
            save_to_disk(&path, &settings(&app));
        }
    });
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
    let mut context = tauri::generate_context!();
    update::choose_install_mode(context.config_mut());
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
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            // Nothing is registered for someone who hasn't agreed to the widget.
            sync_autostart(app.handle(), loaded.consent_accepted && loaded.open_on_startup);

            let (pc_wanted, wanted) = mpsc::channel();
            app.manage(AppState {
                settings: Mutex::new(loaded),
                settings_path,
                settings_dirty: AtomicBool::new(false),
                last_codex_good: Mutex::new(None),
                claude_cache: Mutex::new(claude_cache),
                orca: Mutex::new(orca::Selection::default()),
                orca_answer: Mutex::new(None),
                refresh_lock: tokio::sync::Mutex::new(()),
                pc: tokio::sync::watch::Sender::new(None),
                pc_wanted,
                updates: update::Updates::default(),
            });
            window::create_tray(app.handle())?;
            forget_claude_ai(app.handle().clone());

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

            follow_pc(app.handle().clone(), wanted);
            update::follow(app.handle().clone());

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
            has_orca,
            get_settings,
            update_settings,
            accept_consent,
            update::get_update,
            update::install_update,
            window::fit_height,
            window::open_settings,
            window::show_menu,
            window::hide_widget,
            window::quit,
        ])
        .run(context)
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server on this PC. It answers one request after the other, each with the next
    /// status (and headers) and body, and is gone after the last one. Without a status it
    /// lets this request and all later ones wait.
    pub(crate) fn serve(answers: &'static [(&'static str, &'static str)]) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = std::io::Read::read(&mut stream, &mut [0; 4096]);
                if status.is_empty() {
                    std::thread::sleep(Duration::from_secs(60));
                }
                let length = body.len();
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
            }
        });
        url
    }

    #[test]
    fn a_file_is_never_seen_half_written() {
        let dir = std::env::temp_dir().join(format!("fuel-light-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        write_whole(&path, "0").unwrap();
        let read = path.clone();
        let reader = std::thread::spawn(move || {
            (0..3000).filter_map(|_| std::fs::read_to_string(&read).ok()).all(|text| !text.is_empty())
        });
        for n in 1..100 {
            write_whole(&path, &n.to_string()).unwrap();
        }
        assert!(reader.join().unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "99");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failures_come_as_the_page_expects_them() {
        let json = |failure| serde_json::to_value::<Failure>(failure).unwrap();
        assert_eq!(json(Failure::RateLimited(23)), serde_json::json!({ "kind": "rateLimited", "detail": 23 }));
        assert_eq!(json(Failure::TimedOut), serde_json::json!({ "kind": "timedOut" }));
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
}
