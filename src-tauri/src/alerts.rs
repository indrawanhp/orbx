//! Threshold alerts: one notification per tier per window per level (80, 95).

use std::collections::HashMap;

use crate::poller::{ProviderUsage, Status};

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub provider: String,
    pub tier_label: String,
    pub level: u8,
    pub percent: f64,
}

/// Per provider+tier: the reset time of the window being tracked and the highest level already fired.
#[derive(Default)]
pub struct AlertState(HashMap<(String, String), (Option<String>, u8)>);

fn level_of(percent: f64) -> u8 {
    if percent >= 95.0 {
        95
    } else if percent >= 80.0 {
        80
    } else {
        0
    }
}

/// Alerts newly earned by this reading. Only fresh (`Ok`) data can alert.
pub fn crossings(state: &mut AlertState, usage: &ProviderUsage) -> Vec<Alert> {
    if usage.status != Status::Ok {
        return vec![];
    }
    let mut out = vec![];
    for t in &usage.tiers {
        let entry = state.0.entry((usage.provider.clone(), t.id.clone())).or_insert((t.resets_at.clone(), 0));
        if entry.0 != t.resets_at {
            *entry = (t.resets_at.clone(), 0); // new window: re-arm
        }
        let level = level_of(t.percent);
        if level > entry.1 {
            entry.1 = level;
            out.push(Alert { provider: usage.provider.clone(), tier_label: t.label.clone(), level, percent: t.percent });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poller::{ProviderUsage, Status};
    use crate::providers::UsageTier;

    fn usage(status: Status, percent: f64, resets_at: &str) -> ProviderUsage {
        ProviderUsage {
            provider: "claude".into(),
            status,
            tiers: vec![UsageTier { id: "session".into(), label: "Session".into(), percent, resets_at: Some(resets_at.into()), window_seconds: Some(18_000), detail: None }],
            plan: None,
            fetched_at: None,
            message: None,
        }
    }
    const W1: &str = "2026-12-13T05:00:00Z";
    const W2: &str = "2026-12-13T10:00:00Z";

    #[test]
    fn first_reading_at_82_fires_the_80_alert_once() {
        let mut s = AlertState::default();
        let a = crossings(&mut s, &usage(Status::Ok, 82.0, W1));
        assert_eq!(a.len(), 1);
        assert_eq!((a[0].level, a[0].tier_label.as_str()), (80, "Session"));
        assert!(crossings(&mut s, &usage(Status::Ok, 84.0, W1)).is_empty());
    }

    #[test]
    fn crossing_95_after_80_fires_the_95_alert() {
        let mut s = AlertState::default();
        crossings(&mut s, &usage(Status::Ok, 82.0, W1));
        let a = crossings(&mut s, &usage(Status::Ok, 96.0, W1));
        assert_eq!(a.iter().map(|x| x.level).collect::<Vec<_>>(), [95]);
    }

    #[test]
    fn jumping_straight_to_97_fires_only_the_95_alert() {
        let mut s = AlertState::default();
        crossings(&mut s, &usage(Status::Ok, 10.0, W1));
        let a = crossings(&mut s, &usage(Status::Ok, 97.0, W1));
        assert_eq!(a.iter().map(|x| x.level).collect::<Vec<_>>(), [95]);
    }

    #[test]
    fn a_new_window_rearms_the_alerts() {
        let mut s = AlertState::default();
        crossings(&mut s, &usage(Status::Ok, 96.0, W1));
        assert!(crossings(&mut s, &usage(Status::Ok, 96.0, W1)).is_empty());
        assert_eq!(crossings(&mut s, &usage(Status::Ok, 81.0, W2)).len(), 1);
    }

    #[test]
    fn stale_or_failed_usage_never_alerts() {
        let mut s = AlertState::default();
        assert!(crossings(&mut s, &usage(Status::Stale, 99.0, W1)).is_empty());
        assert!(crossings(&mut s, &usage(Status::Error, 99.0, W1)).is_empty());
        assert!(crossings(&mut s, &usage(Status::SignedOut, 99.0, W1)).is_empty());
    }
}
