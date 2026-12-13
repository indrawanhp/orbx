# ORBX — Universal AI Usage Monitor (design)

Tagline: One Orbit. Every Intelligence.

## Intent
A small widget that sits on the normal Windows 10/11 taskbar and shows remaining AI credit/usage at a glance, so the user never gets surprised by a limit. Claude first, then Kiro and Codex.

## Goals
- Compact taskbar widget: one ring/bar per provider (Claude, then Kiro, Codex).
- Click opens a flyout: every tier (Session/Weekly/Opus for Claude), reset time, burn-rate and projection to 100%, Refresh.
- Warning when usage nears the limit.
- Claude needs no API key: reuse the Claude Code login.

## Non-goals / anti-goals
- Not a full dock or taskbar replacement. The native Windows taskbar keeps running.
- None of Lucent's other widgets (weather, media, prayer times, etc.).
- Must not store or leak the user's tokens; read-only access to provider credentials.

## Constraints
- Tauri v2 + React + TypeScript, Windows 10/11 only.
- Claude usage endpoint is unofficial and may change: poller must fail soft and show a clear stale/error state.

## Approaches considered
1. **Fork Lucent and strip it down.** Fast start, but drags in dock/appbar/window-manager code that works against "small widget".
2. **Fresh project, port patterns from Lucent (chosen).** Re-implement the Rust poller (token read + refresh, `api.anthropic.com/api/oauth/usage`, sessionKey fallback), the tier/projection logic and usage bars. Lucent is MIT, so reuse is allowed.
3. **Pure web/Electron tray app.** Rejected: user asked for Tauri.

## Decisions (as agreed)
- Fresh project in `ORBX/`, Lucent used as reference source.
- Taskbar-docked widget coexisting with the native taskbar.
- Claude via `~/.claude/.credentials.json` OAuth token, refreshed when expired; fallback to claude.ai sessionKey.

## Left to the builder / my calls
- Exact docking technique (borderless always-on-top window positioned over the taskbar vs. appbar) — investigate in Lucent's `appbar.rs`/`taskbar.rs`; my call: always-on-top window aligned to the taskbar, no appbar reservation.
- Kiro and Codex data sources: unknown, research needed (local CLI auth/usage files first). Ship Claude first with a provider interface so they plug in later.
- Poll interval (my call: 5 min, plus manual refresh) and warning thresholds (my call: 80% amber, 95% red).
