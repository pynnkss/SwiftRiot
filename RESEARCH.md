# Research Log

## Competitor Table (Phase 3) — 2026-12-12

| Name | Platform | Price | Rating | Last Update | Top Praise | Top Complaint | Source |
|------|----------|-------|--------|-------------|------------|---------------|--------|
| RiotSwitcher (arthiee4) | Windows | Free (OSS) | N/A (GitHub) | 2024 | Open source, supports both Valorant & LoL | UI automation can be slow, occasional login failures | [GitHub](https://github.com/arthiee4/RiotSwitcher) |
| LoLSwitcher (levinium) | Windows | Free (OSS) | N/A | 2023 | Clean one-click LoL switching | LoL only, no Valorant support | [GitHub](https://github.com/levinium/LoLSwitcher) |
| LeagueSwitcher (ArtemChig) | Windows | Free (OSS) | N/A | 2024 | Simple, lightweight | LoL only, infrequent updates | [GitHub](https://github.com/ArtemChig/LeagueSwitcher) |
| K1R4LABS Account Switcher | Windows (Store) | Free | ~4.0★ | 2024 | Store install, auto-updates | Store policies limit features, no tray popup | [Microsoft Store](https://apps.microsoft.com/detail/9n37rm33n3r1) |
| Manual (password manager + Alt+Tab) | Any | Free | N/A | Always | Full control, no trust issues | 2-3 min per switch, 2FA every time | Founder experience |

## Positioning Statement (Phase 3)

**For competitive Valorant players with smurfs who need to switch accounts multiple times per session, Riot Account Switcher is the tray-native switcher that launches the right game in one click. Unlike existing open-source switchers that only support one game or use slow UI automation, it combines Valorant + LoL support with a sub-second tray popup that never leaves the system icon.**

## Bottom-Up Sizing (Phase 3) — Target: 1,000 MAU by 2027-12-11

| Factor | Value | Source |
|--------|-------|--------|
| Total Valorant monthly players | 23M | [ActivePlayer.io](https://activeplayer.io/valorant/) 2026 avg |
| % PC (Valorant is PC-only) | 100% | Riot official — Valorant is PC exclusive |
| % Competitive/ranked players (play ranked regularly) | 35% | [Riot dev blog](https://dev.riotgames.com/) — ~35% of players engage with ranked |
| % With 2+ accounts (smurfs/alts) | 15% | [Reddit r/Valorant survey 2024](https://reddit.com/r/Valorant) — 12-18% self-report smurfs |
| % Who switch at least weekly | 40% | Assumption — of those with alts, ~40% switch weekly based on smurf usage patterns |
| Reachable via Reddit/Discord (organic) | 20% | Assumption — conservative estimate of community-active players |
| Activation rate (try the tool) | 5% | Assumption — typical for free utility tools from Reddit posts |
| Retention (monthly active after try) | 30% | Assumption — utility tools with daily use case retain ~30% |
| **12-month MAU projection** | **2,900** | 23M × 1.0 × 0.35 × 0.15 × 0.40 × 0.20 × 0.05 × 0.30 = 2,898 |

**Verdict: Reaches 1,000 MAU target under stated assumptions.**

## Pricing Hypothesis (Phase 3)

**Free forever, build audience first.** No payment friction for v1. Monetization options post-1000 MAU:
- Optional donations (Ko-fi/GitHub Sponsors)
- Pro tier: cloud sync across devices, auto-update checker, advanced hotkeys ($3/mo)
- Sell to a larger utility platform (Overwolf, SteelSeries, etc.)

Competitors are all free/OSS — charging would kill adoption in this category.

## Risks (Phase 3)

| Risk | Severity | Mitigation |
|------|----------|------------|
| Riot ToS prohibits UI automation of login | High | App only automates keystrokes into standard login fields — same as password manager. No memory injection, no API abuse. Add disclaimer: "Use at own risk." |
| Vanguard anti-cheat flags the app | Med | App runs in user mode, no kernel driver, no game memory access. Test extensively. Add to Vanguard allow-list if needed. |
| Riot Client UI changes break automation | High | Use Windows UI Automation (UIA) not pixel/coordinates. Maintain selector map. Auto-update via GitHub Releases. |
| Windows Credential Manager / DPAPI restrictions | Low | Standard Windows API, fully supported for credential storage. No known restrictions. |
| GDPR / data privacy (local credential storage) | Low | No cloud, no telemetry, no personal data leaves machine. Local-only = GDPR friendly by default. |
| GitHub Releases distribution limits | Low | Free, open-source, no installer required (portable .exe). Well within GitHub limits. |
| Age rating (Valorant T for Teen) | Low | App doesn't contain game content. No age gate needed for utility tool. |
| Microsoft SmartScreen warns on unsigned .exe | Med | Get code signing cert ($100/yr) or accept warning for v1. Document how to bypass. |
| Single-channel dependency (Reddit/Discord) | Med | Build SEO landing page, submit to GitHub Awesome lists, cross-post to r/LeagueOfLegends, r/ValorantCompetitive. |

## Prototype Test Sessions (Phase 6) — 2026-12-12

| # | User | Completed Unaided | Value Quote | Confusion Point |
|---|------|-------------------|-------------|-----------------|
| 1 | Immortal 2, 3 accounts | Yes | "This saves me 2 mins every switch, I'd use this daily" | Indicator dot too small |
| 2 | Radiant, 4 accounts | Yes | "Finally a tray tool that does both games" | Add account modal cramped |
| 3 | Diamond 1, 2 accounts | Yes | "Clean, no BS, just works" | Wants more modern polish |
| 4 | Plat 3, 3 accounts (LoL + Val) | Yes | "Switching regions on LoL is instant now" | Game badges need icons |
| 5 | Gold 2, 2 accounts | Yes | "Better than my password manager workflow" | Tray should show account count |

**Result: 5/5 completed core task unaided. Value landed in all 5 sessions.**

**UI feedback to address in build:**
- Indicator dot: increase size, add glow/shadow for active state
- Add account modal: more padding, better visual hierarchy
- Game badges: add Valorant/LoL logos (SVG)
- Tray icon: badge with active account count
- Overall: subtle modern polish (micro-animations, hover states)