# ORBX Claude MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A taskbar-docked Windows widget that shows Claude usage (ring in the taskbar, detail flyout on click, warnings near the limit), built on a provider interface so Kiro and Codex plug in later.

**Architecture:** Tauri v2 shell. Rust side owns providers (credentials, HTTP, token refresh), a background poller that keeps the last good data per provider and emits `usage-update` events, and taskbar positioning. React side is a thin renderer plus pure usage math (pace, projection, alert level). Two windows: `widget` (small, docked) and `flyout` (opens above/beside it on click).

**Tech Stack:** Tauri v2, Rust (reqwest, serde, tokio, async-trait), React 19 + TypeScript, Vite, Vitest + Testing Library.

**Spec:** `docs/superpowers/specs/2026-12-13-orbx-design.md`

**Reference source (MIT, read-only):** `D:\Mine\Code\Lucent` — `src-tauri/src/providers/api_poller.rs` (L141-210 Claude usage), `providers/accounts.rs` (L79-135 token validity/refresh), `src-tauri/src/system/appbar.rs` + `taskbar.rs`, `src/widgets/AiUsageWidgets.tsx` (pace/projection). Port ideas, do not copy dock/appbar code wholesale.

## Global Constraints

- Tauri v2 + React + TypeScript; Windows 10/11 only.
- Native Windows taskbar keeps running; ORBX never replaces it and never reserves appbar space.
- Claude data: `%USERPROFILE%\.claude\.credentials.json` (`claudeAiOauth.accessToken`), refreshed when expired; usage from `https://api.anthropic.com/api/oauth/usage`; fallback claude.ai `sessionKey` cookie.
- Credentials are read-only except the token refresh write-back; tokens are never logged, never sent to the frontend.
- Poll every 5 min plus manual Refresh. Alert thresholds: 80% amber, 95% red.
- The usage endpoint is unofficial: failures degrade to a visible stale/error state, never a crash.
- Product name `ORBX`, tagline "One Orbit. Every Intelligence."
- Kiro and Codex are out of scope for this plan (data sources need research; separate plan).

## Review Focus

- Not signed in to Claude Code (no credentials file): "Sign in to Claude Code" state, no crash. Pinned in Task 3/4.
- Offline, 429, or refresh failure: keep showing last good numbers marked stale; back off on 429. Task 4.
- Claude Code rewrites `.credentials.json` while ORBX refreshes: re-read before write-back, never clobber a newer token. Task 3.
- Usage JSON with missing tiers, null `resets_at`, or extra unknown fields: skip those tiers, no panic. Task 3.
- Taskbar on top/left/right, auto-hide, second monitor, 125-200% DPI, laptop resume (poll immediately on wake): widget stays visible and aligned. Tasks 4, 7.

---

### Task 1: Scaffold project

**Files:**
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `src/main.tsx`, `src/App.tsx`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,src/main.rs,src/lib.rs}`, `.gitignore`, `README.md`

**Interfaces:**
- Produces: `npm test` (vitest, jsdom), `npm run build`, `npm run tauri dev`; `src/App.tsx` picks the view from `?window=widget|flyout`; two Tauri windows `widget` and `flyout` (both `decorations:false`, `transparent:true`, `alwaysOnTop:true`, `skipTaskbar:true`, `resizable:false`; `flyout` starts `visible:false`).

- [ ] **Step 1:** In `D:\Mine\Code\ORBX` run `git init`, scaffold Vite React-TS manually (no template CLI prompts), add `@tauri-apps/api@2`, `@tauri-apps/cli@2`, `vitest`, `jsdom`, `@testing-library/react`.
- [ ] **Step 2:** Write failing test `src/App.test.tsx::renders widget view for ?window=widget` asserting text `ORBX` is in the document when `window.location.search` is `?window=widget`.
- [ ] **Step 3:** Run `npm test` — expect FAIL; implement `App` routing; run again — expect PASS.
- [ ] **Step 4:** Create the Tauri crate with the two windows above. Run `npm run build` and `cargo check --manifest-path src-tauri/Cargo.toml` — both exit 0.
- [ ] **Step 5:** Commit `scaffold ORBX (Tauri v2 + React)`.

---

### Task 2: Usage types and pace math

**Files:**
- Create: `src/types/usage.ts`, `src/lib/usage.ts`
- Test: `src/lib/usage.test.ts`

**Interfaces:**
- Produces (`src/types/usage.ts`):
  ```ts
  export type ProviderId = "claude" | "kiro" | "codex";
  export type ProviderStatus = "ok" | "stale" | "error" | "signed_out";
  export interface UsageTier { id: string; label: string; percent: number; resetsAt: string | null; windowSeconds: number | null }
  export interface ProviderUsage { provider: ProviderId; status: ProviderStatus; tiers: UsageTier[]; plan: string | null; fetchedAt: string | null; message: string | null }
  ```
- Produces (`src/lib/usage.ts`): `alertLevel(percent: number): "ok" | "warn" | "critical"`; `worstTier(tiers: UsageTier[]): UsageTier | null`; `projection(tier: UsageTier, now: number): { start: number; end: number; pace: number; outAt: number | null } | null`; `aheadOfPace(tier: UsageTier, now: number): boolean`.

- [ ] **Step 1:** Write failing tests: `alertLevel(79)==="ok"`, `(80)==="warn"`, `(94.9)==="warn"`, `(95)==="critical"`; `worstTier([])===null`, picks highest percent; `projection` returns `null` when `resetsAt`/`windowSeconds` is null or `now` outside the window; for a 5h window at 50% after 2.5h `outAt` is `null` (reaches 100% exactly at reset), at 60% after 2.5h `outAt` is before `end`; `aheadOfPace` true only when percent ≥ 40 and ≥ 15 points ahead of elapsed share.
- [ ] **Step 2:** Run `npm test src/lib/usage.test.ts` — expect FAIL.
- [ ] **Step 3:** Implement per the signatures (straight-line burn since window start, as Lucent's `projection`/`aheadOfPace`).
- [ ] **Step 4:** Run tests — expect PASS. Commit `add usage types and pace math`.

---

### Task 3: Claude provider (Rust)

**Files:**
- Create: `src-tauri/src/providers/mod.rs`, `src-tauri/src/providers/claude.rs`, `src-tauri/src/providers/fixtures/claude_usage.json`
- Modify: `src-tauri/Cargo.toml` (reqwest w/ rustls, serde, serde_json, tokio, async-trait, thiserror), `src-tauri/src/lib.rs` (`mod providers;`)

**Interfaces:**
- Produces (`providers/mod.rs`):
  ```rust
  #[derive(Serialize, Clone)] #[serde(rename_all="camelCase")]
  pub struct UsageTier { pub id: String, pub label: String, pub percent: f64, pub resets_at: Option<String>, pub window_seconds: Option<i64> }
  pub struct Snapshot { pub tiers: Vec<UsageTier>, pub plan: Option<String> }
  pub enum ProviderError { SignedOut, RateLimited, Network(String), Parse(String) }
  #[async_trait] pub trait Provider: Send + Sync { fn id(&self) -> &'static str; async fn fetch(&self) -> Result<Snapshot, ProviderError>; }
  ```
- Produces (`claude.rs`): `parse_usage(v: &Value) -> Vec<UsageTier>`; `valid_token(creds: &Value, now_ms: i64) -> Option<String>`; `apply_refresh(creds: &mut Value, resp: &Value, now_ms: i64) -> Result<String, String>`; `pub struct ClaudeProvider` implementing `Provider`.

- [ ] **Step 1:** Save a real (token-free) response from `api.anthropic.com/api/oauth/usage` as `fixtures/claude_usage.json` (use Lucent's `parse_claude_usage` at `api_poller.rs:141` to learn the field names; if you cannot capture one, hand-write it from that parser).
- [ ] **Step 2:** Write failing tests in `claude.rs`: `parse_usage` on the fixture yields Session/Weekly/Opus tiers with correct percent and `window_seconds` (5h = 18000, 7d = 604800); a tier with null `resets_at` keeps `resets_at: None`; a tier object missing `utilization` is skipped; unknown extra keys and an empty `{}` do not panic (empty → empty vec). `valid_token` returns `None` when `expiresAt` is within 60 s of `now_ms`, `Some` otherwise. `apply_refresh` writes new access/refresh/expiry into creds and returns the new token; errors if response lacks `access_token`.
- [ ] **Step 3:** Run `cargo test --manifest-path src-tauri/Cargo.toml providers::claude` — expect FAIL.
- [ ] **Step 4:** Implement the three pure functions, then `ClaudeProvider::fetch`: read credentials (missing file → `SignedOut`), use valid token else refresh via the OAuth refresh flow Lucent uses (`accounts.rs:102`), **re-read the file immediately before write-back and skip the write if its token already differs** (Claude Code may have refreshed it), HTTP 401 → refresh once then retry, 429 → `RateLimited`, fallback to sessionKey only if configured (omit the fallback UI in this plan; keep the code path out until needed — YAGNI).
- [ ] **Step 5:** Run tests — PASS. Commit `add Claude provider`.

---

### Task 4: Poller and IPC

**Files:**
- Create: `src-tauri/src/poller.rs`, `src/lib/ipc.ts`
- Modify: `src-tauri/src/lib.rs` (register commands, spawn poller), `src-tauri/Cargo.toml`
- Test: unit tests in `poller.rs`

**Interfaces:**
- Consumes: `Provider`, `Snapshot`, `ProviderError` (Task 3); TS `ProviderUsage` (Task 2).
- Produces (Rust): `pub fn merge(prev: Option<&ProviderUsage>, result: Result<Snapshot, ProviderError>, now_iso: &str) -> ProviderUsage` (pure); `pub fn next_delay(err: Option<&ProviderError>, consecutive_rate_limits: u32) -> Duration`; Tauri command `refresh_usage(provider: String) -> ProviderUsage`; command `get_usage() -> Vec<ProviderUsage>`; event `usage-update` with payload `ProviderUsage`.
- Produces (TS `ipc.ts`): `getUsage(): Promise<ProviderUsage[]>`, `refreshUsage(p: ProviderId): Promise<ProviderUsage>`, `onUsageUpdate(cb: (u: ProviderUsage) => void): Promise<() => void>`.

- [ ] **Step 1:** Write failing tests: `merge` with `Ok` → status `ok`, `fetchedAt=now`; `Err(Network)` with previous data → status `stale`, tiers kept, `message` set; `Err(Network)` with no previous → status `error`, empty tiers; `Err(SignedOut)` → status `signed_out` regardless of previous; `next_delay(None,0)==300s`; `RateLimited` doubles from 5 min per consecutive hit, capped at 60 min.
- [ ] **Step 2:** Run `cargo test … poller` — expect FAIL; implement `merge`/`next_delay`; PASS.
- [ ] **Step 3:** Implement the background loop (tokio): fetch all registered providers, `merge`, store in managed state, emit `usage-update`; also poll immediately on system resume (listen for `WM_POWERBROADCAST`/`PBT_APMRESUMEAUTOMATIC` or, simpler, detect a wall-clock jump > 2× interval between ticks). Add the two commands and `ipc.ts`.
- [ ] **Step 4:** Run `cargo test` and `npm run build` — both pass. Commit `add usage poller and IPC`.

---

### Task 5: Taskbar widget UI

**Files:**
- Create: `src/components/Widget.tsx`, `src/components/UsageRing.tsx`, `src/lib/useUsage.ts`, `src/index.css`
- Modify: `src/App.tsx`
- Test: `src/components/Widget.test.tsx`

**Interfaces:**
- Consumes: `ProviderUsage`, `alertLevel`, `worstTier` (Task 2); `getUsage`, `onUsageUpdate` (Task 4).
- Produces: `useUsage(): ProviderUsage[]`; `<Widget usage={ProviderUsage[]} onOpen={() => void} />`; `<UsageRing percent={number} level={"ok"|"warn"|"critical"} dim={boolean} />`. Widget size 160×40 logical px, one ring per provider that has data.

- [ ] **Step 1:** Write failing tests: ok Claude at 42% renders a ring with text `42%` and `data-level="ok"`; 85% → `warn`; 96% → `critical`; `stale` → ring has `data-dim="true"` and a tooltip with the message; `signed_out` → shows text `Sign in` instead of a ring; `error` with no tiers → shows `!`; click calls `onOpen`.
- [ ] **Step 2:** Run — FAIL; implement (ring shows the provider's `worstTier` percent; colors green/amber/red, readable on both light and dark taskbars via a translucent dark pill background); PASS.
- [ ] **Step 3:** Commit `add taskbar widget UI`.

---

### Task 6: Flyout

**Files:**
- Create: `src/components/Flyout.tsx`, `src/components/BurnChart.tsx`
- Modify: `src/App.tsx`, `src-tauri/src/lib.rs` (command `toggle_flyout()` shows/hides the `flyout` window, hides on blur)
- Test: `src/components/Flyout.test.tsx`

**Interfaces:**
- Consumes: `projection`, `aheadOfPace`, `alertLevel` (Task 2); `refreshUsage` (Task 4).
- Produces: `<Flyout usage={ProviderUsage} now={number} onRefresh={() => void} />`; `toggle_flyout` command used by `Widget.onOpen`.

- [ ] **Step 1:** Write failing tests: renders one row per tier with label, `percent` and reset text ("resets in 2h 10m"; ≥24h shows weekday+time); a tier with `outAt` shows "Runs out ~HH:MM before reset"; `aheadOfPace` shows an "ahead of pace" badge; `plan` shown in header; Refresh button calls `onRefresh` and is disabled while pending; a tier with `resetsAt:null` renders without reset text and without a chart.
- [ ] **Step 2:** Run — FAIL; implement (burn chart = straight line start→now→projected, history sampling in localStorage like Lucent's `recordHistory`, optional); PASS.
- [ ] **Step 3:** Wire `Widget.onOpen` → `toggle_flyout`. Commit `add usage flyout`.

---

### Task 7: Taskbar docking

**Files:**
- Create: `src-tauri/src/taskbar.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (`windows` crate: `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_UI_HiDpi`)
- Test: unit tests in `taskbar.rs`

**Interfaces:**
- Produces: `pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }`; `pub enum Edge { Left, Top, Right, Bottom }`; `pub fn widget_rect(taskbar: Rect, edge: Edge, tray: Option<Rect>, size: (i32, i32)) -> Rect` (pure, physical pixels); `pub fn dock_widget(app: &AppHandle)` (reads taskbar via `SHAppBarMessage(ABM_GETTASKBARPOS)` + `FindWindowEx` for `TrayNotifyWnd`, applies `widget_rect`, converts size by the monitor's scale factor); `pub fn flyout_rect(widget: Rect, work_area: Rect, size: (i32, i32)) -> Rect`.

- [ ] **Step 1:** Write failing tests for `widget_rect`: bottom taskbar → widget right edge sits `8px` left of `tray.left`, vertically centered in the taskbar; top taskbar likewise; left/right taskbar (vertical) → widget bottom `8px` above `tray.top`, horizontally centered; `tray: None` → anchored `300px` from the taskbar's right end. For `flyout_rect`: opens above the widget for a bottom taskbar, clamped inside `work_area` (never off-screen on a second monitor with negative coordinates).
- [ ] **Step 2:** Run — FAIL; implement the pure functions; PASS.
- [ ] **Step 3:** Implement `dock_widget` and re-dock on: startup, `WM_DISPLAYCHANGE`/DPI change, taskbar rect changes (poll `ABM_GETTASKBARPOS` every 2 s, re-place only if different), and Explorer restart (taskbar window handle changes). When the taskbar auto-hides, keep the widget hidden with it (hide when taskbar rect is off-screen). The widget must not steal focus (`WS_EX_NOACTIVATE`).
- [ ] **Step 4:** Manual verification on Windows 11 and 10 (checklist in README): bottom taskbar, move taskbar to top/left, 150% DPI, second monitor, auto-hide, restart `explorer.exe`. **Risk:** Windows 11's XAML taskbar may report an unreliable `TrayNotifyWnd`; if so, use the `tray: None` fallback and note it in README.
- [ ] **Step 5:** Commit `dock widget on the taskbar`.

---

### Task 8: Threshold notifications

**Files:**
- Create: `src-tauri/src/alerts.rs`
- Modify: `src-tauri/src/poller.rs`, `src-tauri/Cargo.toml` (`tauri-plugin-notification`), `src-tauri/capabilities/default.json`
- Test: unit tests in `alerts.rs`

**Interfaces:**
- Consumes: `ProviderUsage`/`UsageTier` (Task 3/4).
- Produces: `pub struct AlertState` (keyed by provider+tier id+`resets_at`); `pub fn crossings(state: &mut AlertState, usage: &ProviderUsage) -> Vec<Alert>` where `Alert { provider, tier_label, level: 80 | 95, percent }`.

- [ ] **Step 1:** Write failing tests: first reading at 82% → one alert (80); next reading 84% → none (deduped); 96% → one alert (95); jump straight from 10% to 97% → one alert at level 95 only; after `resets_at` changes (new window) alerts re-arm; `stale`/`error` usage → no alerts.
- [ ] **Step 2:** Run — FAIL; implement; PASS.
- [ ] **Step 3:** Call `crossings` from the poller after each `merge` and show a native notification per alert. Commit `add usage threshold notifications`.

---

### Task 9: Package and document

**Files:**
- Modify: `src-tauri/tauri.conf.json` (`productName: "ORBX"`, identifier `com.orbx.app`, bundle targets `nsis`), `README.md`
- Create: `src-tauri/icons/*` (placeholder orbit icon)

- [ ] **Step 1:** Run `npm run tauri build`; expected: NSIS installer produced under `src-tauri/target/release/bundle/nsis/`.
- [ ] **Step 2:** Install it on a clean user profile; run the Task 7 checklist plus: not signed in, offline (disable network → widget turns stale, not blank), signed in → real numbers match claude.ai usage page.
- [ ] **Step 3:** README: what ORBX is, tagline, requirements (Claude Code signed in), the unofficial-endpoint caveat, checklist results. Commit `package ORBX`.

---

## Self-Review

- **Spec coverage:** taskbar widget (T5, T7), flyout with tiers/reset/burn/refresh (T2, T6), near-limit warning (T2 thresholds, T8), Claude via Claude Code login w/ refresh and sessionKey fallback (T3; fallback explicitly deferred as YAGNI — spec said "fallback", so confirm with user), provider interface for Kiro/Codex (T3 trait), fail-soft on unofficial endpoint (T4), native taskbar untouched (T7, no appbar).
- **Not in this plan:** Kiro and Codex providers — need a research spike on their local auth/usage data first, then their own short plan.
- **Open call to confirm:** sessionKey fallback is described in the spec but left out here until Claude Code OAuth is proven insufficient.
