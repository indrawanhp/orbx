//! Claude provider: Claude Code's OAuth sign-in (`~/.claude/.credentials.json`) -> usage tiers.
//! Tokens stay in the file (owned by Claude Code) and in this process; only percentages leave it.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use serde_json::{json, Value};

use super::{Provider, ProviderError, Snapshot, UsageTier};

const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const TOKEN_URL: &str = "https://platform.claude.com/v1/oauth/token";
const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const EXPIRY_SKEW_MS: i64 = 60_000;

static REFRESH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Session / Weekly / Opus tiers. Tiers that are absent, null or lack `utilization` are skipped.
pub fn parse_usage(v: &Value) -> Vec<UsageTier> {
    const TIERS: [(&str, &str, &str, i64); 3] = [
        ("five_hour", "session", "Session", 5 * 3600),
        ("seven_day", "weekly", "Weekly", 7 * 86_400),
        ("seven_day_opus", "opus", "Opus", 7 * 86_400),
    ];
    TIERS
        .iter()
        .filter_map(|(key, id, label, window)| {
            let t = v.get(*key)?.as_object()?;
            let percent = num(t.get("utilization")?)?.clamp(0.0, 100.0);
            let resets_at = t.get("resets_at").and_then(|r| r.as_str()).map(String::from);
            Some(UsageTier { id: (*id).into(), label: (*label).into(), percent, resets_at, window_seconds: Some(*window) })
        })
        .collect()
}

fn str_at<'a>(v: &'a Value, pointer: &str) -> Option<&'a str> {
    v.pointer(pointer).and_then(|x| x.as_str()).filter(|s| !s.is_empty())
}

/// Usable access token from a parsed credentials file, unless it expires within 60 s.
pub fn valid_token(creds: &Value, now_ms: i64) -> Option<String> {
    let token = str_at(creds, "/claudeAiOauth/accessToken")?;
    let expires = creds.pointer("/claudeAiOauth/expiresAt").and_then(|v| v.as_i64()).unwrap_or(i64::MAX);
    (expires - EXPIRY_SKEW_MS > now_ms).then(|| token.to_string())
}

/// Merge a token-endpoint response into the credentials, keeping every other field.
pub fn apply_refresh(creds: &mut Value, response: &Value, now_ms: i64) -> Result<String, String> {
    let access = response.get("access_token").and_then(|v| v.as_str()).ok_or("token response has no access_token")?.to_string();
    let oauth = creds
        .get_mut("claudeAiOauth")
        .and_then(|o| o.as_object_mut())
        .ok_or("credentials file has no claudeAiOauth section")?;
    oauth.insert("accessToken".into(), json!(access));
    if let Some(r) = response.get("refresh_token").and_then(|v| v.as_str()) {
        oauth.insert("refreshToken".into(), json!(r));
    }
    if let Some(secs) = response.get("expires_in").and_then(|v| v.as_i64()) {
        oauth.insert("expiresAt".into(), json!(now_ms + secs * 1000));
    }
    Ok(access)
}

/// Only write back if nobody (Claude Code) rotated the refresh token while we were refreshing.
pub fn should_write_back(refreshed_from: &str, on_disk: &Value) -> bool {
    str_at(on_disk, "/claudeAiOauth/refreshToken") == Some(refreshed_from)
}

pub fn plan(creds: &Value) -> Option<String> {
    str_at(creds, "/claudeAiOauth/subscriptionType").map(String::from)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn read_json(path: &PathBuf) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Write next to the original, then rename over it: a crash never leaves a half-written file.
fn write_atomic(path: &PathBuf, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.orbx-tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

pub struct ClaudeProvider {
    client: reqwest::Client,
    creds_path: Option<PathBuf>,
}

impl ClaudeProvider {
    pub fn new() -> Self {
        let creds_path = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".claude").join(".credentials.json"));
        Self { client: reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build().expect("http client"), creds_path }
    }

    /// A usable token (refreshing when expired or `force`). Missing credentials -> `SignedOut`.
    async fn token(&self, force: bool) -> Result<(String, Value), ProviderError> {
        let path = self.creds_path.as_ref().ok_or(ProviderError::SignedOut)?;
        let _guard = REFRESH_LOCK.lock().await;
        let mut creds = read_json(path).ok_or(ProviderError::SignedOut)?;
        if !force {
            if let Some(t) = valid_token(&creds, now_ms()) {
                return Ok((t, creds));
            }
        }
        let refresh = str_at(&creds, "/claudeAiOauth/refreshToken").ok_or(ProviderError::SignedOut)?.to_string();
        let scopes = creds
            .pointer("/claudeAiOauth/scopes")
            .and_then(|s| s.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "))
            .unwrap_or_else(|| "user:inference user:profile".into());
        let resp = self
            .client
            .post(TOKEN_URL)
            .json(&json!({ "grant_type": "refresh_token", "refresh_token": refresh, "client_id": CLIENT_ID, "scope": scopes }))
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;
        let status = resp.status();
        if status.as_u16() == 429 {
            return Err(ProviderError::RateLimited);
        }
        let body: Value = resp.json().await.map_err(|e| ProviderError::Parse(e.to_string()))?;
        if !status.is_success() {
            // A rejected refresh token means the Claude Code session is gone.
            return Err(if status.as_u16() == 400 || status.as_u16() == 401 { ProviderError::SignedOut } else { ProviderError::Network(format!("token refresh HTTP {}", status.as_u16())) });
        }
        // Claude Code may have rotated the file while we were on the network: re-read before writing.
        match read_json(path) {
            Some(latest) if !should_write_back(&refresh, &latest) => {
                let t = valid_token(&latest, now_ms()).ok_or(ProviderError::SignedOut)?;
                Ok((t, latest))
            }
            _ => {
                let t = apply_refresh(&mut creds, &body, now_ms()).map_err(ProviderError::Parse)?;
                write_atomic(path, &creds).map_err(ProviderError::Network)?;
                Ok((t, creds))
            }
        }
    }

    async fn usage(&self, token: &str) -> Result<Value, (u16, ProviderError)> {
        let resp = self
            .client
            .get(USAGE_URL)
            .bearer_auth(token)
            .header("anthropic-beta", "oauth-2025-04-20")
            .send()
            .await
            .map_err(|e| (0, ProviderError::Network(e.to_string())))?;
        let code = resp.status().as_u16();
        match code {
            200..=299 => resp.json().await.map_err(|e| (code, ProviderError::Parse(e.to_string()))),
            429 => Err((code, ProviderError::RateLimited)),
            401 => Err((code, ProviderError::SignedOut)),
            _ => Err((code, ProviderError::Network(format!("HTTP {code}")))),
        }
    }
}

impl Default for ClaudeProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Provider for ClaudeProvider {
    fn id(&self) -> &'static str {
        "claude"
    }

    async fn fetch(&self) -> Result<Snapshot, ProviderError> {
        let (token, creds) = self.token(false).await?;
        let usage = match self.usage(&token).await {
            // Revoked early (e.g. signed in elsewhere): rotate once and retry.
            Err((401, _)) => {
                let (fresh, _) = self.token(true).await?;
                self.usage(&fresh).await.map_err(|(_, e)| e)?
            }
            other => other.map_err(|(_, e)| e)?,
        };
        Ok(Snapshot { tiers: parse_usage(&usage), plan: plan(&creds) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn fixture() -> Value {
        serde_json::from_str(include_str!("fixtures/claude_usage.json")).unwrap()
    }

    #[test]
    fn parse_usage_reads_session_weekly_opus() {
        let t = parse_usage(&fixture());
        let ids: Vec<_> = t.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["session", "weekly", "opus"]);
        assert_eq!(t[0].percent, 42.0);
        assert_eq!(t[0].window_seconds, Some(18_000));
        assert_eq!(t[1].percent, 17.5); // string utilization is accepted
        assert_eq!(t[1].window_seconds, Some(604_800));
    }

    #[test]
    fn parse_usage_keeps_null_reset_as_none() {
        assert_eq!(parse_usage(&fixture())[2].resets_at, None);
    }

    #[test]
    fn parse_usage_skips_tier_without_utilization() {
        let t = parse_usage(&json!({ "five_hour": { "resets_at": "2026-12-13T05:00:00+00:00" }, "seven_day": { "utilization": 5 } }));
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].id, "weekly");
    }

    #[test]
    fn parse_usage_survives_empty_and_garbage() {
        assert!(parse_usage(&json!({})).is_empty());
        assert!(parse_usage(&json!([1, 2])).is_empty());
        assert!(parse_usage(&json!({ "five_hour": "oops", "seven_day": null })).is_empty());
    }

    fn creds(expires_at: i64) -> Value {
        json!({ "claudeAiOauth": { "accessToken": "A", "refreshToken": "R", "expiresAt": expires_at, "subscriptionType": "max" } })
    }

    #[test]
    fn valid_token_rejects_token_expiring_within_60s() {
        assert_eq!(valid_token(&creds(1_000_000 + 59_000), 1_000_000), None);
        assert_eq!(valid_token(&creds(1_000_000 + 61_000), 1_000_000), Some("A".into()));
    }

    #[test]
    fn apply_refresh_updates_tokens_and_keeps_other_fields() {
        let mut c = creds(0);
        let tok = apply_refresh(&mut c, &json!({ "access_token": "A2", "refresh_token": "R2", "expires_in": 3600 }), 10_000).unwrap();
        assert_eq!(tok, "A2");
        assert_eq!(c["claudeAiOauth"]["refreshToken"], "R2");
        assert_eq!(c["claudeAiOauth"]["expiresAt"], 10_000 + 3_600_000);
        assert_eq!(c["claudeAiOauth"]["subscriptionType"], "max");
    }

    #[test]
    fn apply_refresh_errors_without_access_token() {
        assert!(apply_refresh(&mut creds(0), &json!({ "error": "x" }), 0).is_err());
    }

    #[test]
    fn write_back_skipped_when_file_was_refreshed_by_someone_else() {
        // We refreshed from refresh token "R", but Claude Code already rotated it to "R9".
        let mut theirs = creds(0);
        theirs["claudeAiOauth"]["refreshToken"] = json!("R9");
        assert!(!should_write_back("R", &theirs));
        assert!(should_write_back("R", &creds(0)));
    }

    #[test]
    fn plan_comes_from_subscription_type() {
        assert_eq!(plan(&creds(0)), Some("max".into()));
        assert_eq!(plan(&json!({})), None);
    }
}
