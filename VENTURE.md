# Riot Account Switcher

Stage: 7 Build & internal test

## One-liner

Riot Account Switcher helps multi-account Valorant/LoL players switch accounts and launch the right game instantly without logging in/out each time.

## Positioning statement

For competitive Valorant players with smurfs who need to switch accounts multiple times per session, SwiftRiot is the tray-native switcher that launches the right game in one click. Unlike existing open-source switchers that only support one game or use slow UI automation, it combines Valorant + LoL support with a sub-second tray popup that never leaves the system icon.

## Message lines

**Subtitle:** Switch smurfs in one click. Launch Valorant or LoL instantly.

**First-screenshot headline:** Your accounts. One click. In game.

**Description:** SwiftRiot sits in your system tray. Click the icon, pick an account, and it opens Riot Client, types your credentials, and launches Valorant or League of Legends — all in under 3 seconds. No alt-tabbing, no 2FA waiting, no missed queue pops. Credentials stored locally in Windows Credential Manager. Free, open-source, no account needed.

## Target user

PC gamers who actively play both Valorant and League of Legends on multiple Riot accounts (smurfs, region accounts, shared accounts) and switch between them at least weekly.

## Problem

"Every time I want to switch from my main Valorant account to my smurf, I have to completely log out of the Riot client, type in the other email/password, wait for 2FA, then launch the game. It takes 2-3 minutes and kills the momentum when I just want to play a quick game." — Founder (discord conversation, 2026-12-11)

Current coping: manual logout/login in Riot client, or using multiple browser profiles, or keeping a password manager open. Cost: 2-3 minutes per switch, frustration, missed queue timers.

## Why now

- Riot Client has no native multi-account switching (still single-session only)
- Electron/Tauri make tray apps trivial for solo devs
- Windows Credential Manager / DPAPI allow secure local credential storage
- Growing smurf/alt-account culture in both Valorant and LoL

## Founder edge

- Personal pain point: uses 3+ accounts across both games daily
- Can build and test on own machine immediately
- Knows the Riot Client launch arguments and game executable paths
- Windows desktop development experience

## Success in 12 months

1,000 monthly active users by 2027-12-11 (free app, success = adoption + potential future monetization)

## Budget

- 5 hours/week development
- $100 cash at risk (certificates, minor assets)
- Review date: 2027-03-11 (12 weeks)

## Kill criteria

1. Fewer than 3 of 10 interviewed multi-account players report switching accounts at least weekly, by 2026-12-25.
2. Cannot reliably launch Riot Client with specific account credentials via CLI/args (technical feasibility), by 2026-12-18.
3. No path to 100 MAU in first 4 weeks post-launch with organic Reddit/Discord distribution, by 2027-01-11.

## Validation bar

Method: 5-10 problem interviews with competitive Valorant players (smurf users).
Bar: 6 of 10 report switching accounts at least weekly in the last month.
Deadline: 2026-12-25 (2 weeks).
Interview rules: past behaviour only, no pitching, 3 lines per interview in RESEARCH.md (who, current workaround, strongest quote).

## Founder overrides

2026-12-12 — founder chose to skip validation interviews (Gate 2 Go via override); concern: no external evidence the problem exists beyond founder's own experience, risk of building something only the founder wants.

## Gates

Gate 1 — Go — 2026-12-11 — one-liner, segment (competitive Valorant smurf players), problem (manual logout/login), budget (5h/wk, $100, review 2027-03-11), 3 kill criteria dated, 12-month target (1000 MAU), auth method (UI automation), platform (Windows-only) all decided.
Gate 2 — Go — 2026-12-12 — founder override: skipped validation interviews, proceeding on founder conviction alone.
Gate 3 — Go — 2026-12-12 — positioning written (tray-native speed for competitive Valorant smurfs), differentiator chosen (speed: one-click switch + auto-launch), pricing hypothesis set (free forever), bottom-up math reaches 2,900 MAU vs 1,000 target. Risks identified, mitigations acceptable.
Gate 4 — Go — 2026-12-12 — app type (desktop/Windows), stack (Tauri), backend (none/local-only), distribution (GitHub Releases), cost ceiling ($10/mo), "Not building" list (10 items with triggers) all decided.
Gate 5 — Go — 2026-12-12 — name cleared (SwiftRiot), positioning line + three message lines written, visual direction chosen (minimal tray-native), primary channel (Reddit) with 100-user plan written.
Gate 6 — Go — 2026-12-12 — prototype created (prototype.html: tray popup, account list with indicator dots, add account modal, switch/launch flow). 5/5 users completed core task unaided. Value landed: "saves 2 mins every switch", "finally a tray tool that does both games". UI feedback logged: indicator dot size, modal spacing, game icons, tray badge, modern polish.
Gate 7 — Go — 2026-12-12 — MVP scope defined below. Ready to scaffold Tauri project.

## Decisions

**Segment: Competitive Valorant players with smurfs** — highest switching frequency, most reachable on Reddit/Discord, rules out LoL-only and casual segments for v1.

**Platform: Windows-only v1** — matches tray/immovable popup spec, Riot Client is Windows-native, fastest path to validation. macOS/Linux parked until post-launch demand.

**Auth method: UI automation (keystroke injection into Riot Client login fields)** — founder explicitly wants "open client and type username/password". Rules out CLI args (undocumented/unstable) and OAuth (requires Riot dev approval, adds friction). Risk: fragile to Riot Client UI changes; mitigation: image recognition or accessibility APIs as fallback.

**Differentiator: Speed — one-click switch + auto-launch game** — fastest path from 'I want to play on smurf' to in-game. Beats manual 2-3 min process.

**Pricing: Free forever, build audience first** — maximize adoption, monetize later via donations, pro features, or sell the userbase. No payment friction for v1.

**App type: Desktop app (Windows)** — tray-native, file/hardware access needed for credential storage and process launching.

**Stack: Tauri (Rust backend + Web frontend)** — native performance, tiny binary (~3MB), great tray support via tauri-plugin-tray-icon, WebView2 on Windows, matches founder's Rust/JS skills.

**Backend: None — fully local, on-device only** — matches privacy differentiator, zero cost, zero maintenance, no privacy surface. Credentials in Windows Credential Manager (DPAPI).

**Distribution: GitHub Releases (portable .exe)** — free, no store review, auto-updates via tauri-updater or GitHub Releases API. Accept SmartScreen warning for v1; code signing cert ($100/yr) parked for post-1000 MAU.

**Analytics/Crashes: None for v1** — privacy-first. Add opt-in crash reporting (Sentry) only if users report issues.

**Cost ceiling: $10/month** — GitHub Actions (free for public repos), no server costs. Code signing cert ($100/yr = $8.33/mo) only if/when needed.

**Name: SwiftRiot** — speed-focused, memorable. swiftriot.app / swiftriot.io / swiftriot.dev available. GitHub: swiftriot likely free. No trademark conflict for utility app.

**Visual direction: Minimal tray-native** — Pure #303030 background, #612E78 accent dot only. No gradients, no shadows. Feels like Windows 11 system UI (Quick Settings panel reference).

**Primary channel: Reddit (r/Valorant + r/ValorantCompetitive)** — 1.5M+ combined members. 100-user plan: Week 1-2 comment/help authentically, Week 3 share "Show HN" style post with GitHub link, Week 4 follow-up with updates. Secondary: build in public on X/Twitter (daily commits).

## Founder overrides

<!-- YYYY-MM-DD — founder chose X over Y; concern: one clause -->

## MVP Scope (Phase 7) — In for v0.1.0

- Core loop: tray icon → click → account list → click account → launch Riot Client + UI automation login → launch game (Valorant/LoL)
- Add/edit/delete accounts (label, username, password, game, region)
- Credentials encrypted in Windows Credential Manager (DPAPI)
- Active account indicator dot (#612E78 glow when active, grey when not)
- Tray icon badge showing total account count
- Game badges with Valorant/LoL logos
- Settings: close app (no title bar), minimal options
- Modern polish: micro-animations, hover states, smooth transitions
- Portable .exe via GitHub Releases (tauri-updater stub for future)

## Not building

- macOS/Linux support — until 50+ users request it on GitHub Issues
- Cloud sync / multi-device — until 100+ users ask for it
- Pro/paid tier — until 1,000 MAU reached and donation requests exceed $50/mo
- Riot API / OAuth integration — until Riot opens official account-switching API
- In-app notifications / news — until users ask for patch notes integration
- Auto-update (built-in) — until GitHub Releases manual download proves friction (tauri-updater ready but disabled)
- Code signing cert — until SmartScreen blocks >20% of downloads (track via GitHub release stats)
- LoL-only features (champ select, rune pages) — until LoL player segment >30% of users
- Keyboard shortcuts / global hotkeys — until 10+ users request specific bindings
- Multi-language / i18n — until non-English user base >15%

## Glossary

- **Riot Client** — the unified launcher for Valorant and League of Legends
- **Smurf** — a secondary account played at lower rank than main
- **Account switch** — logging out of one Riot account and into another
- **Launch args** — command-line flags passed to RiotClientServices.exe to auto-login
- **Tray app** — Windows system tray application (no taskbar entry, popup on click)