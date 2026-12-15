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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub tiers: Vec<UsageTier>,
    pub plan: Option<String>,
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
