//! Provider interface: each AI service turns its local sign-in into a `Snapshot` of usage tiers.

pub mod claude;
pub mod kiro;

use async_trait::async_trait;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageTier {
    pub id: String,
    pub label: String,
    pub percent: f64,
    pub resets_at: Option<String>,
    pub window_seconds: Option<i64>,
    /// Optional extra line for the flyout, e.g. "3.6 / 2000 credits".
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub tiers: Vec<UsageTier>,
    pub plan: Option<String>,
}

#[cfg(test)]
mod home_tests {
    use super::pick_home;
    use std::ffi::OsString;
    use std::path::PathBuf;

    #[test]
    fn pick_home_prefers_userprofile_then_home() {
        let some = |s: &str| Some(OsString::from(s));
        assert_eq!(pick_home(some("U"), some("H")), Some(PathBuf::from("U")));
        assert_eq!(pick_home(None, some("H")), Some(PathBuf::from("H")));
        assert_eq!(pick_home(None, None), None);
    }

    #[test]
    fn pick_home_ignores_empty_values() {
        let some = |s: &str| Some(OsString::from(s));
        assert_eq!(pick_home(some(""), some("H")), Some(PathBuf::from("H")));
        assert_eq!(pick_home(some(""), some("")), None);
    }
}

/// First non-empty of `USERPROFILE` (Windows) then `HOME`.
pub fn pick_home(userprofile: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>) -> Option<std::path::PathBuf> {
    [userprofile, home].into_iter().flatten().find(|v| !v.is_empty()).map(std::path::PathBuf::from)
}

/// The current user's home directory, where each CLI keeps its sign-in files.
pub fn home_dir() -> Option<std::path::PathBuf> {
    pick_home(std::env::var_os("USERPROFILE"), std::env::var_os("HOME"))
}

/// What to sign in to, for the "Sign in to ..." message of a signed-out provider.
pub fn sign_in_hint(provider: &str) -> &'static str {
    match provider {
        "claude" => "Claude Code",
        "kiro" => "Kiro",
        _ => "your account",
    }
}

#[derive(thiserror::Error, Debug, PartialEq, Clone)]
pub enum ProviderError {
    #[error("not signed in")]
    SignedOut,
    #[error("rate limited")]
    RateLimited,
    #[error("network: {0}")]
    Network(String),
    #[error("unexpected response: {0}")]
    Parse(String),
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    async fn fetch(&self) -> Result<Snapshot, ProviderError>;
}
