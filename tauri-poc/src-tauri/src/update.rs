//! New versions. Once a day the widget asks GitHub for the latest one, and a click installs
//! it. It takes only what is signed with our key, see `pubkey` in `tauri.conf.json`.

use crate::{window, AppState};
use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::utils::{config::BundleType, platform::bundle_type};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Until the next attempt if GitHub couldn't be reached.
const RETRY: Duration = Duration::from_secs(60 * 60);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
/// The installer has a few MB.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<(Update, News)>>,
    settings_changed: tokio::sync::Notify,
}

/// What the pages say about a new version.
#[derive(Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct News {
    version: String,
    /// Of the installer, while it is on its way.
    percent: Option<u8>,
    has_failed: bool,
}

/// The installer for one user needs no window: the widget goes, and a few seconds later the
/// new one is there. The one for all users has to ask for permission, and only a window can.
pub fn choose_install_mode(config: &mut tauri::Config) {
    let mode = if bundle_type() == Some(BundleType::Nsis) { "quiet" } else { "passive" };
    if let Some(updater) = config.plugins.0.get_mut("updater") {
        updater["windows"] = serde_json::json!({ "installMode": mode });
    }
}

/// Looks for new versions as long as the settings allow it.
pub fn follow(app: AppHandle) {
    // A copy that comes straight from the compiler has no installer.
    if bundle_type().is_none() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            let settings = crate::settings(&app);
            let found = if settings.consent_accepted && settings.check_updates {
                look(&app).await
            } else {
                Ok(None)
            };
            let pause = if found.is_ok() { INTERVAL } else { RETRY };
            if let Ok(update) = found {
                replace(&app, update);
            }
            let settings_changed = &app.state::<AppState>().updates.settings_changed;
            let _ = tokio::time::timeout(pause, settings_changed.notified()).await;
        }
    });
}

pub fn settings_changed(app: &AppHandle) {
    app.state::<AppState>().updates.settings_changed.notify_one();
}

async fn look(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    let handle = app.clone();
    let updater = app
        .updater_builder()
        .timeout(ANSWER_TIMEOUT)
        .on_before_exit(move || {
            crate::flush_settings(&handle.state());
            window::show_tray_icon(&handle, false);
        })
        .build()?;
    let mut update = updater.check().await?;
    if let Some(update) = &mut update {
        update.timeout = Some(DOWNLOAD_TIMEOUT);
    }
    Ok(update)
}

fn replace(app: &AppHandle, update: Option<Update>) {
    let state = app.state::<AppState>();
    let Ok(mut found) = state.updates.found.lock() else { return };
    if found.as_ref().is_some_and(|(_, news)| news.percent.is_some()) {
        return;
    }
    *found = update.map(|update| {
        let news = News { version: update.version.clone(), percent: None, has_failed: false };
        (update, news)
    });
    let _ = app.emit("update", found.as_ref().map(|(_, news)| news));
}

/// Returns the update that the news are about, unless there is nothing new about it.
fn change(app: &AppHandle, change: impl FnOnce(&mut News)) -> Option<Update> {
    let state = app.state::<AppState>();
    let mut found = state.updates.found.lock().ok()?;
    let (update, news) = found.as_mut()?;
    let before = news.clone();
    change(news);
    if *news == before {
        return None;
    }
    let _ = app.emit("update", &*news);
    Some(update.clone())
}

#[tauri::command]
pub fn get_update(app: AppHandle) -> Option<News> {
    let state = app.state::<AppState>();
    let found = state.updates.found.lock().ok()?;
    found.as_ref().map(|(_, news)| news.clone())
}

#[tauri::command]
pub async fn install_update(app: AppHandle) {
    let begin = |news: &mut News| {
        if news.percent.is_none() {
            (news.percent, news.has_failed) = (Some(0), false);
        }
    };
    // Nothing for a second click.
    let Some(update) = change(&app, begin) else { return };
    let mut loaded = 0;
    let on_chunk = |bytes: usize, all: Option<u64>| {
        loaded += bytes as u64;
        let percent = all.map_or(0, |all| (loaded * 100 / all.max(1)).min(100));
        change(&app, |news| news.percent = Some(percent as u8));
    };
    // If the installer starts, the widget ends in here.
    if update.download_and_install(on_chunk, || ()).await.is_err() {
        window::show_tray_icon(&app, true);
        change(&app, |news| (news.percent, news.has_failed) = (None, true));
    }
}
