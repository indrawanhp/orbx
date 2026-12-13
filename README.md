# ORBX

**One Orbit. Every Intelligence.**

A small widget that sits on the normal Windows 10/11 taskbar, next to the notification area, and shows how much of your AI usage you have left. Claude first; Kiro and Codex are planned.

- Click the widget for a flyout: every tier (Session / Weekly / Opus), reset time, burn-rate projection, Refresh.
- Native notification at 80% and 95% of a window.
- The Windows taskbar keeps running as usual. ORBX never replaces it or reserves space.

## Requirements

- Windows 10/11, WebView2 (preinstalled on Windows 11).
- Claude Code signed in (`~/.claude/.credentials.json`). ORBX reads that file and refreshes the token when it expires; no API key needed.

**Caveat:** the usage endpoint (`api.anthropic.com/api/oauth/usage`) is unofficial and may change. If it fails, ORBX shows the last good numbers dimmed (stale) instead of crashing.

## Develop

```
npm install
npm run tauri dev     # run the app
npm test              # React tests
cargo test --manifest-path src-tauri/Cargo.toml   # Rust tests
npm run tauri build   # NSIS installer in src-tauri/target/release/bundle/nsis/
```

Needs Node, Rust (MSVC toolchain) and Visual Studio Build Tools (C++).

## Manual checklist (needs a real desktop)

- [ ] Bottom taskbar: widget sits left of the tray, vertically centered.
- [ ] Move taskbar to top / left / right: widget follows within ~2 s.
- [ ] 125%, 150%, 200% display scaling.
- [ ] Second monitor with the taskbar on it; flyout stays on screen.
- [ ] Taskbar auto-hide: widget hides and shows with it.
- [ ] Restart `explorer.exe`: widget re-docks.
- [ ] Not signed in to Claude Code: widget shows "Sign in".
- [ ] Offline: widget turns dim (stale), not blank.
- [ ] Signed in: numbers match claude.ai usage.
- [ ] Windows 11 risk: if `TrayNotifyWnd` is unreliable, the widget falls back to 300 px from the taskbar's right end.

Design and plan: `docs/superpowers/`.
