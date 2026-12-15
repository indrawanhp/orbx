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

const EXPIRY_SKEW_SECS: i64 = 60;
const DEFAULT_REGION: &str = "us-east-1";

#[derive(Debug, PartialEq, Clone)]
pub struct Token {
    pub access: String,
    pub external_idp: bool,
}

#[derive(Debug, PartialEq)]
pub enum TokenError {
    Expired,
    Invalid,
}

/// Usable token from Kiro's token file, unless it expires within 60 s. Never refreshes: Kiro owns the file.
pub fn read_token(file: &Value, now: chrono::DateTime<chrono::Utc>) -> Result<Token, TokenError> {
    let access = file.get("accessToken").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or(TokenError::Invalid)?;
    let expires = file
        .get("expiresAt")
        .and_then(|v| v.as_str())
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .ok_or(TokenError::Invalid)?;
    if expires.timestamp() - EXPIRY_SKEW_SECS <= now.timestamp() {
        return Err(TokenError::Expired);
    }
    let external_idp = file.get("authMethod").and_then(|v| v.as_str()) == Some("external_idp");
    Ok(Token { access: access.into(), external_idp })
}

/// The profile ARN from an `enterprise-management/*/entry.json`, only if it looks like a CodeWhisperer ARN.
pub fn profile_arn(entry: &Value) -> Option<String> {
    entry.get("profileArn").and_then(|v| v.as_str()).filter(|s| s.starts_with("arn:aws:codewhisperer:")).map(String::from)
}

/// `xx-name-N` (e.g. `us-east-1`, `us-gov-west-1`): lowercase words and a final digit, nothing else.
fn valid_region(r: &str) -> bool {
    let parts: Vec<&str> = r.split('-').collect();
    let (first, last) = (parts.first(), parts.last());
    parts.len() >= 3
        && first.is_some_and(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_lowercase()))
        && last.is_some_and(|p| p.len() == 1 && p.bytes().all(|b| b.is_ascii_digit()))
        && parts[1..parts.len() - 1].iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase()))
}

pub fn region_of(arn: &str) -> Option<String> {
    let parts: Vec<&str> = arn.split(':').collect();
    (parts.len() >= 4 && parts[0] == "arn" && parts[2] == "codewhisperer" && valid_region(parts[3])).then(|| parts[3].to_string())
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// `GetUsageLimits` URL on the `q.<region>` host (the `codewhisperer.` host is unreachable on some networks).
pub fn usage_url(host_override: Option<&str>, arn: Option<&str>) -> String {
    let host = match host_override {
        Some(h) => h.to_string(),
        None => format!("q.{}.amazonaws.com", arn.and_then(region_of).as_deref().unwrap_or(DEFAULT_REGION)),
    };
    let mut url = format!("https://{host}/getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST");
    if let Some(a) = arn {
        url.push_str("&profileArn=");
        url.push_str(&percent_encode(a));
    }
    url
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

    fn at(s: &str) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc)
    }

    fn token_file(method: &str) -> Value {
        json!({ "accessToken": "A", "expiresAt": "2026-12-15T04:33:57.057Z", "authMethod": method })
    }

    #[test]
    fn read_token_valid() {
        let t = read_token(&token_file("external_idp"), at("2026-12-15T03:00:00Z")).unwrap();
        assert_eq!(t, Token { access: "A".into(), external_idp: true });
        let t = read_token(&token_file("social"), at("2026-12-15T03:00:00Z")).unwrap();
        assert!(!t.external_idp);
    }

    #[test]
    fn read_token_expired_within_60s() {
        let f = token_file("external_idp");
        assert_eq!(read_token(&f, at("2026-12-15T04:32:58Z")), Err(TokenError::Expired)); // 59 s left
        assert!(read_token(&f, at("2026-12-15T04:32:56Z")).is_ok()); // 61 s left
    }

    #[test]
    fn read_token_invalid() {
        let now = at("2026-12-15T03:00:00Z");
        assert_eq!(read_token(&json!({ "expiresAt": "2026-12-15T04:33:57Z" }), now), Err(TokenError::Invalid));
        assert_eq!(read_token(&json!({ "accessToken": "", "expiresAt": "2026-12-15T04:33:57Z" }), now), Err(TokenError::Invalid));
        assert_eq!(read_token(&json!({ "accessToken": "A", "expiresAt": "soon" }), now), Err(TokenError::Invalid));
        assert_eq!(read_token(&json!({ "accessToken": "A" }), now), Err(TokenError::Invalid));
    }

    const ARN: &str = "arn:aws:codewhisperer:us-east-1:123456789012:profile/ABC";

    #[test]
    fn profile_arn_accepts_only_codewhisperer_arn() {
        assert_eq!(profile_arn(&json!({ "profileArn": ARN })), Some(ARN.into()));
        assert_eq!(profile_arn(&json!({ "profileArn": "https://evil" })), None);
        assert_eq!(profile_arn(&json!({})), None);
    }

    #[test]
    fn region_of_extracts_and_validates() {
        assert_eq!(region_of(ARN), Some("us-east-1".into()));
        assert_eq!(region_of("arn:aws:codewhisperer:eu-central-1:1:profile/A"), Some("eu-central-1".into()));
        assert_eq!(region_of("arn:aws:codewhisperer:evil.com/x:1:profile/A"), None);
        assert_eq!(region_of("arn:aws:codewhisperer::1:profile/A"), None);
        assert_eq!(region_of("not an arn"), None);
    }

    #[test]
    fn usage_url_builds_q_host() {
        let enc = "arn%3Aaws%3Acodewhisperer%3Aus-east-1%3A123456789012%3Aprofile%2FABC";
        assert_eq!(
            usage_url(None, Some(ARN)),
            format!("https://q.us-east-1.amazonaws.com/getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST&profileArn={enc}")
        );
        assert_eq!(usage_url(None, None), "https://q.us-east-1.amazonaws.com/getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST");
        assert!(usage_url(None, Some("arn:aws:codewhisperer:eu-central-1:1:profile/A")).starts_with("https://q.eu-central-1.amazonaws.com/"));
        assert!(usage_url(Some("proxy.example"), None).starts_with("https://proxy.example/getUsageLimits?"));
    }

    #[test]
    fn usage_url_falls_back_to_default_region_on_bad_arn() {
        assert!(usage_url(None, Some("arn:aws:codewhisperer:evil.com/x:1:profile/A")).starts_with("https://q.us-east-1.amazonaws.com/"));
    }
}
