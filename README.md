# ORBX

**One Orbit. Every Intelligence.**

A tray icon that shows how much of your AI usage you have left (the icon itself shows the percent). Claude and Kiro are supported; Codex is planned.

- Click the tray icon for a liquid-glass flyout: every tier (Session / Weekly / Opus), reset time, burn-rate projection, Refresh.
- Native notification at 80% and 95% of a window.
- Optional: right-click the tray icon > "Show / hide taskbar widget" docks a small widget next to the tray. Off by default, because Windows 11 raises the taskbar above ordinary windows when it is clicked and can cover the widget.
- Tip: drag the ORBX icon out of the tray overflow (^) onto the taskbar so it is always visible.

## Requirements

- Windows 10/11, WebView2 (preinstalled on Windows 11).
- Claude Code signed in (`~/.claude/.credentials.json`). ORBX reads that file and refreshes the token when it expires; no API key needed.
- Kiro IDE signed in (token in `~/.aws/sso/cache`). ORBX only reads it and never refreshes it, so if Kiro has been closed for over an hour the widget shows the last numbers as stale until you open Kiro. It uses Kiro's private usage endpoint (`GetUsageLimits` on `q.<region>.amazonaws.com`), which may change without notice; set `ORBX_KIRO_HOST` to use another host.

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

## Credits

Provider logos (Claude, Codex, Kiro) are from [LobeHub lobe-icons](https://github.com/lobehub/lobe-icons) (MIT, see `design/logo/providers/LICENSE-lobe-icons.txt`). The logos themselves are trademarks of their owners and are used here only to identify each provider.
