//! Kiro provider: the Kiro IDE's sign-in token (read-only) -> monthly credit usage.
//! `GetUsageLimits` is a private endpoint; every parser here tolerates missing or odd fields.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde_json::Value;

use super::{Provider, ProviderError, Snapshot, UsageTier};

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

/// Up to two decimals, trailing zeros dropped (3.60 -> 3.6, 3.00 -> 3).
fn fmt_num(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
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
        detail: Some(format!("{} / {} credits", fmt_num(used), fmt_num(limit))),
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

/// Token files in `~/.aws/sso/cache`, in order. The first is verified (enterprise login); the second is the
/// expected Builder ID / social name and is unverified: a wrong guess only means "signed out".
const TOKEN_FILES: [&str; 2] = ["kiro-auth-token-code.json", "kiro-auth-token.json"];
const EXPIRED_MSG: &str = "Kiro sign-in expired - open Kiro to refresh it";

/// First valid token among the candidate files. No file -> `SignedOut`; files but none usable -> expired hint.
pub fn load_token(dir: &Path, now: chrono::DateTime<chrono::Utc>) -> Result<Token, ProviderError> {
    let mut found = false;
    for name in TOKEN_FILES {
        let Ok(text) = std::fs::read_to_string(dir.join(name)) else { continue };
        found = true;
        if let Some(t) = serde_json::from_str::<Value>(&text).ok().and_then(|v| read_token(&v, now).ok()) {
            return Ok(t);
        }
    }
    Err(if found { ProviderError::Network(EXPIRED_MSG.into()) } else { ProviderError::SignedOut })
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

/// Newest `entry.json` under `~/.kiro/enterprise-management/*/` that carries a profile ARN.
fn find_profile_arn(home: &Path) -> Option<String> {
    std::fs::read_dir(home.join(".kiro").join("enterprise-management"))
        .ok()?
        .filter_map(|e| {
            let path = e.ok()?.path().join("entry.json");
            let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
            let arn = profile_arn(&serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?)?;
            Some((modified, arn))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, arn)| arn)
}

pub struct KiroProvider {
    client: reqwest::Client,
    home: Option<PathBuf>,
    host_override: Option<String>,
}

impl KiroProvider {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build().expect("http client"),
            home: super::home_dir(),
            host_override: std::env::var("ORBX_KIRO_HOST").ok().filter(|h| !h.is_empty()),
        }
    }
}

impl Default for KiroProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Provider for KiroProvider {
    fn id(&self) -> &'static str {
        "kiro"
    }

    async fn fetch(&self) -> Result<Snapshot, ProviderError> {
        let home = self.home.as_ref().ok_or(ProviderError::SignedOut)?;
        let token = load_token(&home.join(".aws").join("sso").join("cache"), chrono::Utc::now())?;
        let url = usage_url(self.host_override.as_deref(), find_profile_arn(home).as_deref());
        let mut req = self.client.get(url).bearer_auth(&token.access);
        if token.external_idp {
            req = req.header("TokenType", "EXTERNAL_IDP");
        }
        let resp = req.send().await.map_err(|e| ProviderError::Network(e.without_url().to_string()))?;
        let code = resp.status().as_u16();
        match code {
            200..=299 => {}
            429 => return Err(ProviderError::RateLimited),
            // Kiro rejected the token (expired early / revoked): its IDE will refresh it, so this is never "signed out".
            401 | 403 => return Err(ProviderError::Network(EXPIRED_MSG.into())),
            _ => return Err(ProviderError::Network(format!("HTTP {code}"))),
        }
        let body: Value = resp.json().await.map_err(|e| ProviderError::Parse(e.to_string()))?;
        let tiers = parse_usage(&body);
        if tiers.is_empty() {
            return Err(ProviderError::Parse("no credit usage in response".into()));
        }
        Ok(Snapshot { tiers, plan: plan(&body) })
    }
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
        assert_eq!(t[0].detail.as_deref(), Some("3.6 / 2000 credits"));
    }

    #[test]
    fn detail_shows_used_and_limit_without_float_noise() {
        let d = |used: f64, limit: f64| parse_usage(&with_entry(json!({ "resourceType": "CREDIT", "currentUsageWithPrecision": used, "usageLimitWithPrecision": limit })))[0].detail.clone();
        assert_eq!(d(12.25, 50.0).as_deref(), Some("12.25 / 50 credits"));
        assert_eq!(d(3.0, 2000.0).as_deref(), Some("3 / 2000 credits"));
        assert_eq!(d(0.1 + 0.2, 1000.0).as_deref(), Some("0.3 / 1000 credits"));
        assert_eq!(d(2500.0, 2000.0).as_deref(), Some("2500 / 2000 credits")); // over the limit: real numbers, percent is clamped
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

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("orbx-kiro-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn no_token_file_is_signed_out() {
        let d = temp_dir("none");
        assert_eq!(load_token(&d, at("2026-12-15T03:00:00Z")).unwrap_err(), ProviderError::SignedOut);
        assert_eq!(load_token(&d.join("missing"), at("2026-12-15T03:00:00Z")).unwrap_err(), ProviderError::SignedOut);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn expired_token_file_asks_to_open_kiro() {
        let d = temp_dir("expired");
        std::fs::write(d.join("kiro-auth-token-code.json"), token_file("external_idp").to_string()).unwrap();
        assert_eq!(
            load_token(&d, at("2026-12-15T05:00:00Z")).unwrap_err(),
            ProviderError::Network("Kiro sign-in expired - open Kiro to refresh it".into())
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn valid_token_file_loads_and_first_valid_candidate_wins() {
        let d = temp_dir("valid");
        std::fs::write(d.join("kiro-auth-token-code.json"), "{ not json").unwrap();
        std::fs::write(d.join("kiro-auth-token.json"), token_file("social").to_string()).unwrap();
        let t = load_token(&d, at("2026-12-15T03:00:00Z")).unwrap();
        assert_eq!(t, Token { access: "A".into(), external_idp: false });
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn usage_url_falls_back_to_default_region_on_bad_arn() {
        assert!(usage_url(None, Some("arn:aws:codewhisperer:evil.com/x:1:profile/A")).starts_with("https://q.us-east-1.amazonaws.com/"));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Manual check against the real endpoint with the local Kiro sign-in:
    /// `cargo test --manifest-path src-tauri/Cargo.toml live_kiro -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_kiro_fetch() {
        let s = KiroProvider::new().fetch().await.expect("fetch");
        println!("plan={:?} tiers={:?}", s.plan, s.tiers);
        assert_eq!(s.tiers.len(), 1);
    }
}

#[cfg(test)]
mod leak {
    use super::*;

    #[tokio::test]
    async fn network_error_message_does_not_expose_the_profile_arn() {
        let home = std::env::temp_dir().join(format!("orbx-kiro-leak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let cache = home.join(".aws").join("sso").join("cache");
        let entry = home.join(".kiro").join("enterprise-management").join("x");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(&entry).unwrap();
        std::fs::write(cache.join("kiro-auth-token-code.json"), r#"{"accessToken":"A","expiresAt":"2099-01-01T00:00:00Z","authMethod":"external_idp"}"#).unwrap();
        std::fs::write(entry.join("entry.json"), r#"{"profileArn":"arn:aws:codewhisperer:us-east-1:123456789012:profile/ABC"}"#).unwrap();
        let mut p = KiroProvider::new();
        p.home = Some(home.clone());
        p.host_override = Some("127.0.0.1:1".into()); // nothing listens there: connection refused
        let err = p.fetch().await.unwrap_err();
        let _ = std::fs::remove_dir_all(&home);
        let ProviderError::Network(msg) = err else { panic!("expected a network error, got {err:?}") };
        assert!(!msg.contains("123456789012") && !msg.contains("profileArn"), "leaked: {msg}");
    }
}
