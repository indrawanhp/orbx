# Kiro Provider Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show Kiro credit usage (one monthly "Credits" tier) next to Claude in the taskbar widget, flyout, tray tooltip and threshold alerts.

**Architecture:** A new `KiroProvider` implements the existing `Provider` trait. It reads the Kiro IDE's token file **read-only**, calls the private `GetUsageLimits` endpoint on the `q.<region>.amazonaws.com` host, and maps the `CREDIT` entry to one `UsageTier`. All parsing and URL/credential logic are pure functions tested against the redacted fixture; `fetch` is a thin wrapper. The poller, alerts and tray already iterate over providers, so only the hardcoded "Claude" spots change (sign-in message, widget label, flyout pages between providers).

**Tech Stack:** Rust (tauri v2, reqwest, serde_json, chrono, async-trait), React + vitest.

**Spec:** `docs/superpowers/specs/2026-12-15-kiro-research.md` (verified request/response, fixture `src-tauri/src/providers/fixtures/kiro_usage.json`). Parent design: `docs/superpowers/specs/2026-12-13-orbx-design.md`; Claude plan: `docs/superpowers/plans/2026-12-13-orbx-claude-mvp.md`.

## Global Constraints

- Poll every 5 min plus manual Refresh (existing poller); alert thresholds 80% amber, 95% red (existing).
- The endpoint is private and unofficial: every failure degrades to a visible stale/error state, never a crash or panic.
- Tokens stay in Kiro's file and in this process; only percentages and plan name leave it. **Never write to or refresh Kiro's token** (refreshing an Entra token can rotate the refresh token and sign the IDE out).
- Request: `GET https://q.<region>.amazonaws.com/getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST[&profileArn=<urlencoded>]`, `Authorization: Bearer <accessToken>`, plus `TokenType: EXTERNAL_IDP` when the token file's `authMethod` is `external_idp`. Do not use `codewhisperer.<region>.amazonaws.com` (connection is dropped on the user's network).
- `percent = currentUsageWithPrecision / usageLimitWithPrecision * 100`, clamped to 0..100. `resetsAt` = `nextDateReset` (epoch seconds) as RFC 3339 UTC. `windowSeconds = 2_592_000` (30 days, approximate). Tier `{id:"credits", label:"Credits"}`; `plan` = `subscriptionInfo.subscriptionTitle`.
- Provider id `kiro`; sign-in hint text "Sign in to Kiro".

## Review Focus

- Kiro not installed or never signed in (no token file): `signed_out` / "Sign in to Kiro", Claude unaffected, no crash. Task 3.
- Kiro IDE closed for more than an hour (token expired): keep showing last numbers as stale with a "open Kiro" message; no refresh attempt, token file untouched. Tasks 2, 3.
- Response drift: missing `usageBreakdownList`, no `CREDIT` entry, limit 0/null, numbers as strings, extra fields: no panic, no tier, surfaced as an error state. Task 1.
- Over-limit / overage use (`currentUsage` > `usageLimit`) or a free/trial plan with a small limit: percent clamps at 100, never NaN/inf. Task 1.
- Region/ARN read from local files is untrusted: a malformed region must not build a host; fall back to `us-east-1`. Task 2.

---

### Task 1: Parse the usage response

**Files:**
- Create: `src-tauri/src/providers/kiro.rs`
- Modify: `src-tauri/src/providers/mod.rs` (add `pub mod kiro;`)
- Uses existing fixture: `src-tauri/src/providers/fixtures/kiro_usage.json`

**Interfaces:**
- Consumes: `UsageTier` from `providers/mod.rs`.
- Produces in `kiro.rs`:
  - `pub fn parse_usage(v: &serde_json::Value) -> Vec<UsageTier>` (zero or one tier)
  - `pub fn plan(v: &serde_json::Value) -> Option<String>`

- [ ] **Step 1: Write failing tests** in `kiro.rs` `#[cfg(test)]`, loading the fixture via `include_str!("fixtures/kiro_usage.json")`:
  - `parse_usage_reads_credit_tier`: one tier, `id=="credits"`, `label=="Credits"`, `percent` within 1e-9 of `0.18`, `window_seconds==Some(2_592_000)`, `resets_at==Some("2027-01-01T00:00:00+00:00")` (use `DateTime::to_rfc3339()`).
  - `plan_is_subscription_title`: `Some("KIRO PRO+")`; `plan(&json!({}))` is `None`.
  - `parse_usage_clamps_over_limit`: entry with `currentUsageWithPrecision` 2500, limit 2000 gives `100.0`.
  - `parse_usage_accepts_string_numbers`: `"3.6"` and `"2000"` strings parse.
  - `parse_usage_skips_bad_entries`: empty `{}`, `[1,2]`, `usageBreakdownList: []`, entry with `resourceType:"OTHER"`, limit `0`, limit `null`, current missing, all return an empty vec (no panic).
  - `parse_usage_prefers_precision_fields_but_falls_back`: only `currentUsage:3`/`usageLimit:2000` present gives `0.15`.
- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml kiro` → FAIL (functions not defined).
- [ ] **Step 3: Implement** both functions. Select the first `usageBreakdownList` entry with `resourceType == "CREDIT"`; numeric reader accepts JSON numbers and numeric strings (same approach as `claude::num`; copy the 6-line helper rather than sharing it); require limit > 0 and finite; `nextDateReset` from the entry, falling back to the top-level one; `resets_at` is `None` if absent.
- [ ] **Step 4: Run** the same command → PASS. Also `cargo test --manifest-path src-tauri/Cargo.toml` all green.
- [ ] **Step 5: Commit** (includes the already-written research doc, fixture and this plan):
  ```bash
  git add docs src-tauri/src/providers
  git commit -m "kiro: research notes, plan, fixture and usage parser"
  ```

---

### Task 2: Token, profile and endpoint helpers

**Files:**
- Modify: `src-tauri/src/providers/kiro.rs`

**Interfaces:**
- Produces in `kiro.rs`:
  ```rust
  pub struct Token { pub access: String, pub external_idp: bool }
  #[derive(Debug, PartialEq)] pub enum TokenError { Expired, Invalid }
  pub fn read_token(file: &Value, now: chrono::DateTime<chrono::Utc>) -> Result<Token, TokenError>
  pub fn profile_arn(entry: &Value) -> Option<String>
  pub fn region_of(arn: &str) -> Option<String>
  pub fn usage_url(host_override: Option<&str>, arn: Option<&str>) -> String
  ```

- [ ] **Step 1: Write failing tests**:
  - `read_token_valid`: `{accessToken:"A", expiresAt:"2026-12-15T04:33:57.057Z", authMethod:"external_idp"}` at `03:00Z` gives `Token{access:"A", external_idp:true}`; `authMethod:"social"` gives `external_idp:false`.
  - `read_token_expired_within_60s`: now = expiry − 59 s → `Err(Expired)`; expiry − 61 s → `Ok`.
  - `read_token_invalid`: missing/empty `accessToken`, or unparsable `expiresAt` → `Err(Invalid)`.
  - `profile_arn_accepts_only_codewhisperer_arn`: `{profileArn:"arn:aws:codewhisperer:us-east-1:123456789012:profile/ABC"}` → `Some`; `"https://evil"`/missing → `None`.
  - `region_of_extracts_and_validates`: above ARN → `Some("us-east-1")`; `arn:aws:codewhisperer:evil.com/x:1:profile/A` and `arn:aws:codewhisperer::1:profile/A` → `None`. Valid shape: `^[a-z]{2}(-[a-z]+)+-\d$` (hand-checked, no regex crate).
  - `usage_url_builds_q_host`: with ARN → `https://q.us-east-1.amazonaws.com/getUsageLimits?origin=AI_EDITOR&resourceType=AGENTIC_REQUEST&profileArn=arn%3Aaws%3Acodewhisperer%3Aus-east-1%3A123456789012%3Aprofile%2FABC`; without ARN → no `profileArn` param, host `q.us-east-1.amazonaws.com`; ARN in `eu-central-1` → `q.eu-central-1.amazonaws.com`; `host_override: Some("proxy.example")` → `https://proxy.example/getUsageLimits?...`.
- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml kiro` → FAIL.
- [ ] **Step 3: Implement** the four functions. Percent-encode the ARN by hand (unreserved chars pass through, everything else `%XX`), no new dependency. Expiry check uses `DateTime::parse_from_rfc3339` and the same 60 s skew as Claude.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `kiro: token, profile and endpoint helpers`.

---

### Task 3: `KiroProvider`, registration, provider-specific sign-in message

**Files:**
- Modify: `src-tauri/src/providers/kiro.rs`, `src-tauri/src/providers/mod.rs`, `src-tauri/src/poller.rs`, `src-tauri/src/tray.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Task 1 and 2 functions; `Provider`, `Snapshot`, `ProviderError`.
- Produces:
  - `pub struct KiroProvider` with `pub fn new() -> Self` and `Default`; `impl Provider` with `id() == "kiro"`.
  - In `providers/mod.rs`: `pub fn sign_in_hint(provider: &str) -> &'static str` returning `"Claude Code"` for `claude`, `"Kiro"` for `kiro`, `"your account"` otherwise.

- [ ] **Step 1: Write failing tests**:
  - `mod.rs` or `poller.rs`: `merge_signed_out_names_the_provider`: `merge("kiro", None, Err(SignedOut), NOW).message == Some("Sign in to Kiro")` and the Claude case still gives `"Sign in to Claude Code"`.
  - `tray.rs`: `tooltip_signed_out_names_the_provider`: kiro signed out → `"Kiro: sign in to Kiro"`; existing Claude test (`"Claude: sign in to Claude Code"`) unchanged.
  - `kiro.rs`: `no_token_file_is_signed_out`, calling a pure helper `pub fn load_token(dir: &Path, now) -> Result<Token, ProviderError>` on an empty temp dir gives `SignedOut`; a dir with only an expired token file gives `Network("Kiro sign-in expired - open Kiro to refresh it")`; a dir with a valid file gives `Ok`. Candidate files, in order: `kiro-auth-token-code.json`, `kiro-auth-token.json` (the second is the expected Builder ID / social name, **unverified on this machine**). First valid wins; if files exist but none is valid → the expired message; none exist → `SignedOut`. Use `std::env::temp_dir()` with a unique subfolder, cleaned up at the end.
- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml` → FAIL.
- [ ] **Step 3: Implement**:
  - `load_token` as described above.
  - `KiroProvider::fetch`: dir `%USERPROFILE%\.aws\sso\cache`; profile ARN from the newest-modified `%USERPROFILE%\.kiro\enterprise-management\*\entry.json` (`None` when absent); host override from env `ORBX_KIRO_HOST`; GET with `reqwest` (20 s timeout, same client setup as Claude), headers per Global Constraints; map 429 → `RateLimited`, 401/403 → the expired message as `Network` (the IDE will refresh the token; never `SignedOut`), other non-2xx → `Network("HTTP <code>")`, bad JSON → `Parse`; empty `parse_usage` result → `Err(Parse("no credit usage in response"))`; success → `Snapshot{tiers, plan}`.
  - `poller::merge` and `tray_tooltip` use `sign_in_hint(provider)` instead of the literal "Claude Code".
  - `lib.rs`: `Store::new(vec![Arc::new(ClaudeProvider::new()), Arc::new(KiroProvider::new())])`.
- [ ] **Step 4: Run** `cargo test --manifest-path src-tauri/Cargo.toml` → all PASS, and `cargo clippy --manifest-path src-tauri/Cargo.toml` shows no new warnings.
- [ ] **Step 5: Commit** `kiro: provider, registration, per-provider sign-in message`.

---

### Task 4: UI shows every provider, one at a time with slide/scroll

**Files:**
- Create: `src/components/FlyoutPager.tsx`, `src/components/FlyoutPager.test.tsx`
- Modify: `src/App.tsx`, `src/components/Widget.tsx`, `src/components/Widget.test.tsx`, `src/index.css` (add pager dot and slide styles next to `.flyout-card`)

**Interfaces:**
- Consumes: `Flyout` (`{usage, now, onRefresh}`), `ProviderIcon`, `providerName`, `ProviderUsage`.
- Produces: `export default function FlyoutPager({ usage, now, onRefresh }: { usage: ProviderUsage[]; now: number; onRefresh: (provider: ProviderId) => void | Promise<void> })`. Shows **one** `Flyout` card at a time (so the window height still hugs the current card via the existing `fit_flyout` observer), plus a switcher row of one icon-dot per provider. Switching: click a dot, mouse wheel / trackpad horizontal scroll over the card, ArrowLeft/ArrowRight keys, and a pointer swipe (drag > 40 px). The card slides horizontally on change (CSS transform/transition, ~150 ms; none under `prefers-reduced-motion`). Order = order of `usage`; wraps at neither end. With one provider the switcher is hidden. Empty list renders the existing "Loading usage…" card. The selected provider is kept by id, so a poll update does not reset the page; if the selected provider disappears, fall back to the first.

- [ ] **Step 1: Write failing tests**:
  - `FlyoutPager.test.tsx::shows only the first provider and a dot per provider`: usages `claude`, `kiro` → "Claude" visible, "Kiro" card content not rendered; two buttons with accessible names "Claude" and "Kiro".
  - `clicking a dot switches provider`; `ArrowRight` then `ArrowLeft` moves forward and back and stops at the ends; a `wheel` event with `deltaX`/`deltaY` > 30 moves one page per gesture (ignore events within 250 ms of the last switch so a trackpad flick does not skip pages).
  - `keeps the selected provider across updates`: rerender with new numbers while Kiro is selected → still Kiro.
  - `Refresh calls onRefresh with the visible provider`: on the Kiro page → `onRefresh("kiro")`.
  - `hides the switcher with one provider` and `renders loading when empty`.
  - `Widget.test.tsx::signed-out chip names the provider`: `kiro` signed out shows label "Kiro" under "Sign in"; claude still shows "Claude Code".
  - `Widget.test.tsx::clicking a chip opens the flyout on that provider` is out of scope (YAGNI); the widget keeps one `onOpen`.
- [ ] **Step 2: Run** `npm test` → FAIL.
- [ ] **Step 3: Implement** `FlyoutPager` and use it in `App.tsx` `FlyoutView` with `refreshUsage`; `Widget.tsx` signed-out label comes from a `{claude:"Claude Code", kiro:"Kiro", codex:"Codex"}` map instead of the literal. Keep the root a single element so the `ResizeObserver` in `FlyoutView` keeps fitting the window.
- [ ] **Step 4: Run** `npm test` and `npm run build` → PASS / exit 0.
- [ ] **Step 5: Commit** `flyout pager: slide between providers`.

---

### Task 5: Run it for real

**Files:** none expected; fix anything found. Modify `README.md` to list Kiro as supported (one line).

- [ ] **Step 1:** With Kiro IDE signed in, run `npm run tauri dev`. Expected: widget shows a Claude chip and a Kiro chip (`0 %` / "Credits" at the time of research); flyout shows one provider with a dot per provider; scrolling/clicking/arrow keys slides to Kiro, whose card shows plan "KIRO PRO+" and a reset in the next 1 Jan; tray tooltip has a "Kiro: Credits 0%" line.
- [ ] **Step 2:** Rename `%USERPROFILE%\.aws\sso\cache\kiro-auth-token-code.json` temporarily (restore it after) and press Refresh: Kiro shows "Sign in to Kiro", Claude unchanged. Restore the file.
- [ ] **Step 3:** Disconnect the network and press Refresh: Kiro goes stale, keeps the numbers, shows "Couldn't refresh: …".
- [ ] **Step 4:** Update `README.md`, run `cargo test --manifest-path src-tauri/Cargo.toml` and `npm test`; both green.
- [ ] **Step 5: Commit** `kiro: verified in app, README`.

---

## Self-Review

- **Spec coverage:** request shape, host, headers, percent/reset/window/plan mapping → Tasks 1–3; read-only token → Tasks 2–3; every UI/alert/tray surface → Tasks 3–4 (flyout pages between providers per user request: slide/scroll, one provider at a time) (alerts and tray already iterate providers; verified in Task 5).
- **Not in this plan (YAGNI):** showing raw credits ("3.6 / 2000") since `UsageTier` only carries percent; Kiro token refresh; Codex; Builder ID/social login verification (candidate filename `kiro-auth-token.json` and omitting `profileArn` are unverified guesses, tolerated by design: wrong guess → `signed_out`, not a crash).
- **Open call for the user:** at 0.18% usage the widget rounds to "0 %". Fine for a monthly pool; say so if you want one decimal for values under 1%.
