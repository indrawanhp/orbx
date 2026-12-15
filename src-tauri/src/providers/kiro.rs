//! Kiro provider: the Kiro IDE's sign-in token (read-only) -> monthly credit usage.
//! `GetUsageLimits` is a private endpoint; every parser here tolerates missing or odd fields.

use serde_json::Value;

use super::UsageTier;

const WINDOW_SECS: i64 = 30 * 86_400;

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// First of `keys` present on `entry` as a number (precise fields first, rounded ones as fallback).
fn first_num(entry: &Value, keys: [&str; 2]) -> Option<f64> {
    keys.iter().find_map(|k| entry.get(*k).and_then(num))
}

/// One "Credits" tier from the `CREDIT` entry. Empty when the entry or a positive limit is missing.
pub fn parse_usage(v: &Value) -> Vec<UsageTier> {
    let Some(entry) = v
        .get("usageBreakdownList")
        .and_then(|l| l.as_array())
        .and_then(|l| l.iter().find(|e| e.get("resourceType").and_then(|r| r.as_str()) == Some("CREDIT")))
    else {
        return vec![];
    };
    let used = first_num(entry, ["currentUsageWithPrecision", "currentUsage"]);
    let limit = first_num(entry, ["usageLimitWithPrecision", "usageLimit"]);
    let (Some(used), Some(limit)) = (used, limit) else { return vec![] };
    if !limit.is_finite() || limit <= 0.0 || !used.is_finite() {
        return vec![];
    }
    let reset = entry.get("nextDateReset").or_else(|| v.get("nextDateReset")).and_then(num);
    let resets_at = reset.and_then(|s| chrono::DateTime::from_timestamp(s as i64, 0)).map(|d| d.to_rfc3339());
    vec![UsageTier {
        id: "credits".into(),
        label: "Credits".into(),
        percent: (used / limit * 100.0).clamp(0.0, 100.0),
        resets_at,
        window_seconds: Some(WINDOW_SECS),
    }]
}

pub fn plan(v: &Value) -> Option<String> {
    v.pointer("/subscriptionInfo/subscriptionTitle").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn fixture() -> Value {
        serde_json::from_str(include_str!("fixtures/kiro_usage.json")).unwrap()
    }

    fn with_entry(entry: Value) -> Value {
        json!({ "usageBreakdownList": [entry] })
    }

    #[test]
    fn parse_usage_reads_credit_tier() {
        let t = parse_usage(&fixture());
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].id, "credits");
        assert_eq!(t[0].label, "Credits");
        assert!((t[0].percent - 0.18).abs() < 1e-9);
        assert_eq!(t[0].window_seconds, Some(2_592_000));
        assert_eq!(t[0].resets_at.as_deref(), Some("2027-01-01T00:00:00+00:00"));
    }

    #[test]
    fn plan_is_subscription_title() {
        assert_eq!(plan(&fixture()), Some("KIRO PRO+".into()));
        assert_eq!(plan(&json!({})), None);
    }

    #[test]
    fn parse_usage_clamps_over_limit() {
        let v = with_entry(json!({ "resourceType": "CREDIT", "currentUsageWithPrecision": 2500.0, "usageLimitWithPrecision": 2000.0 }));
        assert_eq!(parse_usage(&v)[0].percent, 100.0);
    }

    #[test]
    fn parse_usage_accepts_string_numbers() {
        let v = with_entry(json!({ "resourceType": "CREDIT", "currentUsageWithPrecision": "3.6", "usageLimitWithPrecision": "2000" }));
        assert!((parse_usage(&v)[0].percent - 0.18).abs() < 1e-9);
    }

    #[test]
    fn parse_usage_skips_bad_entries() {
        assert!(parse_usage(&json!({})).is_empty());
        assert!(parse_usage(&json!([1, 2])).is_empty());
        assert!(parse_usage(&json!({ "usageBreakdownList": [] })).is_empty());
        assert!(parse_usage(&json!({ "usageBreakdownList": "oops" })).is_empty());
        for entry in [
            json!({ "resourceType": "OTHER", "currentUsageWithPrecision": 1, "usageLimitWithPrecision": 10 }),
            json!({ "resourceType": "CREDIT", "currentUsageWithPrecision": 1, "usageLimitWithPrecision": 0 }),
            json!({ "resourceType": "CREDIT", "currentUsageWithPrecision": 1, "usageLimitWithPrecision": null }),
            json!({ "resourceType": "CREDIT", "usageLimitWithPrecision": 10 }),
        ] {
            assert!(parse_usage(&with_entry(entry)).is_empty());
        }
    }

    #[test]
    fn parse_usage_prefers_precision_fields_but_falls_back() {
        let v = with_entry(json!({ "resourceType": "CREDIT", "currentUsage": 3, "usageLimit": 2000 }));
        assert!((parse_usage(&v)[0].percent - 0.15).abs() < 1e-9);
    }
}
