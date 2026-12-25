//! The last reading of every Claude account, and which endpoints have to be left
//! alone for now. Kept across restarts.
//!
//! Anthropic answers only a handful of usage calls an hour, counted over all
//! programs signed in to the account (Claude Code, Orca, this widget). Asking
//! more often locks them all out for up to an hour, and asking again too early
//! prolongs that.

use crate::claude::ClaudeUsage;
use crate::LAST_GOOD_TTL;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// A younger reading needs no renewal. Orca polls at the same pace.
const FRESH: Duration = minutes(15);
/// Pause after the first, second, … refusal in a row, unless the server asks for
/// more.
const PAUSES: [Duration; 4] = [minutes(5), minutes(15), minutes(30), minutes(60)];
/// Longer pauses are a mistake: of the server, or of a clock that was set back.
const MAX_PAUSE: Duration = minutes(120);

const fn minutes(n: u64) -> Duration {
    Duration::from_secs(n * 60)
}

#[derive(Default, Serialize, Deserialize)]
pub struct ClaudeCache {
    #[serde(skip)]
    path: PathBuf,
    /// By account.
    readings: HashMap<String, Reading>,
    /// By endpoint and account.
    refusals: HashMap<String, Refusals>,
    /// Tokens and cookies the server no longer accepts. Secrets, so never saved.
    #[serde(skip)]
    rejected_logins: HashMap<String, DateTime<Utc>>,
}

#[derive(Serialize, Deserialize)]
struct Reading {
    usage: ClaudeUsage,
    taken_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize)]
struct Refusals {
    in_a_row: u32,
    pause_until: DateTime<Utc>,
}

impl ClaudeCache {
    pub fn load(path: PathBuf) -> ClaudeCache {
        let saved = std::fs::read_to_string(&path).ok();
        let cache = saved.and_then(|raw| serde_json::from_str(&raw).ok());
        ClaudeCache { path, ..cache.unwrap_or_default() }
    }

    fn save(&mut self, now: DateTime<Utc>) {
        self.readings.retain(|_, reading| now <= reading.taken_at + LAST_GOOD_TTL);
        // An ended pause still counts towards the next one for a while.
        self.refusals.retain(|_, refusals| now <= refusals.pause_until + MAX_PAUSE);
        if let Ok(json) = serde_json::to_string(self) {
            let _ = std::fs::write(&self.path, json);
        }
    }

    /// The account's last reading as of `now`, and its age.
    pub fn reading(&self, account: &str, now: DateTime<Utc>) -> Option<(ClaudeUsage, Duration)> {
        let reading = self.readings.get(account)?;
        let age = (now - reading.taken_at).to_std().ok()?;
        let usage = reading.usage.aged(age);
        (age <= LAST_GOOD_TTL && usage.known_limits() > 0).then_some((usage, age))
    }

    /// Whether the last reading is young, and no limit was reset since. Also true
    /// for an account without limits: asking again wouldn't change that.
    pub fn is_fresh(&self, account: &str, now: DateTime<Utc>) -> bool {
        self.readings.get(account).is_some_and(|Reading { usage, taken_at }| {
            (now - *taken_at).to_std().is_ok_and(|age| {
                age < FRESH && usage.aged(age).known_limits() == usage.known_limits()
            })
        })
    }

    /// Keep a reading, unless a newer one is known.
    pub fn keep(
        &mut self,
        account: &str,
        usage: ClaudeUsage,
        taken_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) {
        let known = self.readings.get(account).map(|known| known.taken_at);
        if known.is_none_or(|known| known < taken_at || known > now) {
            self.readings.insert(account.to_string(), Reading { usage, taken_at });
            self.save(now);
        }
    }

    pub fn forget(&mut self, account: &str, now: DateTime<Utc>) {
        self.readings.remove(account);
        self.save(now);
    }

    /// How long the endpoint still has to be left alone.
    pub fn pause(&self, endpoint: &str, now: DateTime<Utc>) -> Option<Duration> {
        let left = (self.refusals.get(endpoint)?.pause_until - now).to_std().ok()?;
        (!left.is_zero() && left <= MAX_PAUSE).then_some(left)
    }

    /// The endpoint refused and asked to wait for `asked`. Returns the pause.
    pub fn refused(&mut self, endpoint: &str, asked: Duration, now: DateTime<Utc>) -> Duration {
        let before = self.refusals.get(endpoint).map_or(0, |refusals| refusals.in_a_row);
        let shortest = PAUSES[(before as usize).min(PAUSES.len() - 1)];
        let pause = asked.clamp(shortest, MAX_PAUSE);
        let refusals = Refusals { in_a_row: before + 1, pause_until: now + pause };
        self.refusals.insert(endpoint.to_string(), refusals);
        self.save(now);
        pause
    }

    /// The server didn't accept this login. Sending it again every minute ends in
    /// an hour-long refusal.
    pub fn reject_login(&mut self, login: &str, now: DateTime<Utc>) {
        self.rejected_logins.retain(|_, at| now < *at + FRESH);
        self.rejected_logins.insert(login.to_string(), now);
    }

    pub fn is_login_rejected(&self, login: &str, now: DateTime<Utc>) -> bool {
        self.rejected_logins.get(login).is_some_and(|at| now < *at + FRESH)
    }

    pub fn answered(&mut self, endpoint: &str, now: DateTime<Utc>) {
        if self.refusals.remove(endpoint).is_some() {
            self.save(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WindowSlice;

    fn cache_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("claude-{name}-{}.json", std::process::id()))
    }

    fn usage(percent: f64, reset_after_seconds: i64) -> ClaudeUsage {
        ClaudeUsage {
            secondary: WindowSlice {
                used_percent: Some(percent),
                reset_after_seconds: Some(reset_after_seconds),
            },
            ..ClaudeUsage::default()
        }
    }

    fn weekly(cache: &ClaudeCache, account: &str, now: DateTime<Utc>) -> Option<(f64, i64, u64)> {
        let (usage, age) = cache.reading(account, now)?;
        let week = usage.secondary;
        Some((week.used_percent?, week.reset_after_seconds?, age.as_secs()))
    }

    #[test]
    fn readings_belong_to_an_account_age_and_survive_a_restart() {
        let path = cache_file("readings");
        let now = Utc::now();
        let mut cache = ClaudeCache::load(path.clone());
        cache.keep("a", usage(7.0, 90_000), now, now);
        cache.keep("b", usage(97.0, 1_200), now, now);
        // An older reading doesn't replace a newer one.
        cache.keep("a", usage(5.0, 90_000), now - minutes(3), now);

        let cache = ClaudeCache::load(path.clone());
        let later = now + minutes(14);
        assert_eq!(weekly(&cache, "a", later), Some((7.0, 89_160, 840)));
        assert_eq!(weekly(&cache, "b", later), Some((97.0, 360, 840)));
        assert_eq!(weekly(&cache, "c", later), None);
        assert!(cache.is_fresh("a", later));
        assert!(!cache.is_fresh("a", now + minutes(15)));
        // Gone once the limit has been reset, or when too old to be useful.
        assert_eq!(weekly(&cache, "b", now + minutes(21)), None);
        assert_eq!(weekly(&cache, "a", now + LAST_GOOD_TTL + minutes(1)), None);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_reset_limit_does_not_take_the_others_along() {
        let path = cache_file("reset");
        let now = Utc::now();
        let mut cache = ClaudeCache::load(path.clone());
        let mut both = usage(7.0, 90_000);
        both.primary = WindowSlice { used_percent: Some(61.0), reset_after_seconds: Some(600) };
        cache.keep("a", both, now, now);
        assert!(cache.is_fresh("a", now + minutes(9)));
        let later = now + minutes(10);
        assert!(!cache.is_fresh("a", later));
        assert_eq!(weekly(&cache, "a", later), Some((7.0, 89_400, 600)));
        assert_eq!(cache.reading("a", later).unwrap().0.primary.used_percent, None);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_rejected_login_is_left_alone_but_a_new_one_is_not() {
        let path = cache_file("rejected");
        let now = Utc::now();
        let mut cache = ClaudeCache::load(path.clone());
        cache.reject_login("old-token", now);
        assert!(cache.is_login_rejected("old-token", now + minutes(14)));
        assert!(!cache.is_login_rejected("old-token", now + minutes(15)));
        assert!(!cache.is_login_rejected("new-token", now));
        cache.keep("a", usage(7.0, 90_000), now, now);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("token"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn an_account_without_limits_is_not_asked_every_minute() {
        let path = cache_file("unlimited");
        let now = Utc::now();
        let mut cache = ClaudeCache::load(path.clone());
        cache.keep("a", ClaudeUsage::default(), now, now);
        assert!(cache.is_fresh("a", now + minutes(1)));
        assert!(cache.reading("a", now + minutes(1)).is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_reading_from_the_future_is_not_trusted() {
        let path = cache_file("clock");
        let now = Utc::now();
        let mut cache = ClaudeCache::load(path.clone());
        // Taken before the clock was set back.
        cache.keep("a", usage(50.0, 90_000), now + minutes(180), now + minutes(180));
        assert!(!cache.is_fresh("a", now));
        cache.keep("a", usage(7.0, 90_000), now, now);
        assert_eq!(weekly(&cache, "a", now), Some((7.0, 90_000, 0)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn refusals_in_a_row_pause_longer_and_longer() {
        let path = cache_file("pauses");
        let mut now = Utc::now();
        let mut cache = ClaudeCache::load(path.clone());
        assert_eq!(cache.pause("cli:a", now), None);
        for expected in [5, 15, 30, 60, 60] {
            // "Retry-After: 0" says nothing about when.
            assert_eq!(cache.refused("cli:a", Duration::ZERO, now), minutes(expected));
            // A restart doesn't make it ask again.
            cache = ClaudeCache::load(path.clone());
            assert_eq!(cache.pause("cli:a", now + minutes(1)), Some(minutes(expected - 1)));
            assert_eq!(cache.pause("cli:b", now), None);
            now += minutes(expected);
            assert_eq!(cache.pause("cli:a", now), None);
        }
        assert_eq!(cache.refused("cli:a", minutes(70), now), minutes(70));
        now += minutes(70);
        cache.answered("cli:a", now);
        assert_eq!(cache.refused("cli:a", minutes(7), now), minutes(7));
        // A clock set back must not silence the panel for days.
        assert_eq!(cache.pause("cli:a", now - minutes(60 * 24)), None);
        std::fs::remove_file(path).unwrap();
    }
}
