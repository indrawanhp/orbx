//! Background poller: keeps the last good data per provider, emits `usage-update`, and backs off.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_notification::NotificationExt;

use crate::alerts::{crossings, AlertState};

use crate::providers::{Provider, ProviderError, Snapshot, UsageTier};

const BASE_DELAY_SECS: u64 = 300;
const MAX_DELAY_SECS: u64 = 3600;
const TICK_MS: i64 = 30_000;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Stale,
    Error,
    SignedOut,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUsage {
    pub provider: String,
    pub status: Status,
    pub tiers: Vec<UsageTier>,
    pub plan: Option<String>,
    pub fetched_at: Option<String>,
    pub message: Option<String>,
}

/// Fold a fetch result into the stored state: keep last good data when a refresh fails.
pub fn merge(provider: &str, prev: Option<&ProviderUsage>, result: Result<Snapshot, ProviderError>, now_iso: &str) -> ProviderUsage {
    let base = |status, message: Option<String>| ProviderUsage { provider: provider.into(), status, tiers: vec![], plan: None, fetched_at: None, message };
    match result {
        Ok(s) => ProviderUsage { tiers: s.tiers, plan: s.plan, fetched_at: Some(now_iso.into()), ..base(Status::Ok, None) },
        Err(ProviderError::SignedOut) => base(Status::SignedOut, Some(format!("Sign in to {}", crate::providers::sign_in_hint(provider)))),
        Err(e) => {
            let message = Some(match &e {
                ProviderError::RateLimited => "Rate limited, will retry later".to_string(),
                ProviderError::Network(m) => format!("Couldn't refresh: {m}"),
                other => other.to_string(),
            });
            match prev.filter(|p| !p.tiers.is_empty()) {
                Some(p) => ProviderUsage { status: Status::Stale, message, ..p.clone() },
                None => base(Status::Error, message),
            }
        }
    }
}

/// Wait before the next poll: 5 min, doubling per consecutive rate limit, capped at 1 h.
pub fn next_delay(err: Option<&ProviderError>, consecutive_rate_limits: u32) -> Duration {
    let secs = match err {
        Some(ProviderError::RateLimited) => BASE_DELAY_SECS.saturating_mul(1u64 << consecutive_rate_limits.min(16)).min(MAX_DELAY_SECS),
        _ => BASE_DELAY_SECS,
    };
    Duration::from_secs(secs)
}

/// True when much more wall-clock time passed than one tick: the machine slept and just woke.
pub fn resumed(last_tick_ms: i64, now_ms: i64, tick_ms: i64) -> bool {
    now_ms - last_tick_ms > tick_ms * 3
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub struct Store {
    providers: Vec<Arc<dyn Provider>>,
    usage: Mutex<HashMap<String, ProviderUsage>>,
    rate_limits: Mutex<HashMap<String, u32>>,
    alerts: Mutex<AlertState>,
}

impl Store {
    pub fn new(providers: Vec<Arc<dyn Provider>>) -> Self {
        Self { providers, usage: Mutex::default(), rate_limits: Mutex::default(), alerts: Mutex::default() }
    }
}

async fn refresh(app: &AppHandle, store: &Store, p: &dyn Provider) -> (ProviderUsage, Option<ProviderError>) {
    let result = p.fetch().await;
    let err = result.as_ref().err().cloned();
    let id = p.id();
    {
        let mut rl = store.rate_limits.lock().unwrap();
        let n = rl.entry(id.into()).or_insert(0);
        *n = if matches!(err, Some(ProviderError::RateLimited)) { *n + 1 } else { 0 };
    }
    let prev = store.usage.lock().unwrap().get(id).cloned();
    let usage = merge(id, prev.as_ref(), result, &chrono::Utc::now().to_rfc3339());
    store.usage.lock().unwrap().insert(id.into(), usage.clone());
    let _ = app.emit("usage-update", &usage);
    let all: Vec<ProviderUsage> = {
        let map = store.usage.lock().unwrap();
        store.providers.iter().filter_map(|p| map.get(p.id()).cloned()).collect()
    };
    crate::tray::update(app, &all);
    let fired = crossings(&mut store.alerts.lock().unwrap(), &usage);
    for a in fired {
        let body = if a.level >= 95 { "Almost out - the limit is close." } else { "You've passed 80% of this window." };
        let _ = app.notification().builder().title(format!("{} usage at {}%", a.tier_label, a.percent.round())).body(body).show();
    }
    (usage, err)
}

pub fn spawn(app: AppHandle, store: Arc<Store>) {
    for p in store.providers.clone() {
        let (app, store) = (app.clone(), store.clone());
        tauri::async_runtime::spawn(async move {
            let (mut due, mut last_tick) = (0i64, now_ms());
            loop {
                let now = now_ms();
                if now >= due || resumed(last_tick, now, TICK_MS) {
                    let (_, err) = refresh(&app, &store, p.as_ref()).await;
                    let n = *store.rate_limits.lock().unwrap().get(p.id()).unwrap_or(&0);
                    due = now_ms() + next_delay(err.as_ref(), n).as_millis() as i64;
                }
                last_tick = now_ms();
                tokio::time::sleep(Duration::from_millis(TICK_MS as u64)).await;
            }
        });
    }
}

#[tauri::command]
pub fn get_usage(store: State<'_, Arc<Store>>) -> Vec<ProviderUsage> {
    let usage = store.usage.lock().unwrap();
    store.providers.iter().filter_map(|p| usage.get(p.id()).cloned()).collect()
}

#[tauri::command]
pub async fn refresh_usage(app: AppHandle, store: State<'_, Arc<Store>>, provider: String) -> Result<ProviderUsage, String> {
    let p = store.providers.iter().find(|p| p.id() == provider).ok_or("unknown provider")?.clone();
    Ok(refresh(&app, &store, p.as_ref()).await.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{ProviderError, Snapshot, UsageTier};

    fn snap(p: f64) -> Snapshot {
        Snapshot {
            tiers: vec![UsageTier { id: "session".into(), label: "Session".into(), percent: p, resets_at: None, window_seconds: None, detail: None }],
            plan: Some("max".into()),
        }
    }
    const NOW: &str = "2026-12-13T10:00:00Z";

    #[test]
    fn merge_ok_sets_status_and_fetched_at() {
        let u = merge("claude", None, Ok(snap(42.0)), NOW);
        assert_eq!(u.status, Status::Ok);
        assert_eq!(u.fetched_at.as_deref(), Some(NOW));
        assert_eq!(u.tiers[0].percent, 42.0);
        assert_eq!(u.plan.as_deref(), Some("max"));
    }

    #[test]
    fn merge_network_error_keeps_previous_data_as_stale() {
        let prev = merge("claude", None, Ok(snap(42.0)), "2026-12-13T09:00:00Z");
        let u = merge("claude", Some(&prev), Err(ProviderError::Network("down".into())), NOW);
        assert_eq!(u.status, Status::Stale);
        assert_eq!(u.tiers[0].percent, 42.0);
        assert_eq!(u.fetched_at.as_deref(), Some("2026-12-13T09:00:00Z"));
        assert!(u.message.unwrap().contains("down"));
    }

    #[test]
    fn merge_network_error_without_previous_is_error_with_no_tiers() {
        let u = merge("claude", None, Err(ProviderError::Network("down".into())), NOW);
        assert_eq!(u.status, Status::Error);
        assert!(u.tiers.is_empty());
    }

    #[test]
    fn merge_signed_out_drops_previous_data() {
        let prev = merge("claude", None, Ok(snap(42.0)), NOW);
        let u = merge("claude", Some(&prev), Err(ProviderError::SignedOut), NOW);
        assert_eq!(u.status, Status::SignedOut);
        assert!(u.tiers.is_empty());
    }

    #[test]
    fn merge_signed_out_names_the_provider() {
        let msg = |p| merge(p, None, Err(ProviderError::SignedOut), NOW).message;
        assert_eq!(msg("kiro").as_deref(), Some("Sign in to Kiro"));
        assert_eq!(msg("claude").as_deref(), Some("Sign in to Claude Code"));
    }

    #[test]
    fn next_delay_is_five_minutes_normally() {
        assert_eq!(next_delay(None, 0).as_secs(), 300);
        assert_eq!(next_delay(Some(&ProviderError::Network("x".into())), 0).as_secs(), 300);
    }

    #[test]
    fn next_delay_doubles_per_rate_limit_and_caps_at_one_hour() {
        let rl = ProviderError::RateLimited;
        assert_eq!(next_delay(Some(&rl), 1).as_secs(), 600);
        assert_eq!(next_delay(Some(&rl), 2).as_secs(), 1200);
        assert_eq!(next_delay(Some(&rl), 9).as_secs(), 3600);
    }

    #[test]
    fn resumed_detects_wall_clock_jump_after_sleep() {
        assert!(!resumed(1_000, 31_000, 30_000));
        assert!(resumed(1_000, 1_000 + 10 * 60_000, 30_000));
    }
}
