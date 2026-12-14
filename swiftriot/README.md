# SwiftRiot

**Switch Riot accounts in one click.** A minimal tray-native app for Valorant and League of Legends players with multiple accounts.

## Features

- 🎯 **One-click switch** — Click tray icon, pick account, launch game instantly
- ⚡ **Sub-3-second launch** — Opens Riot Client, types credentials, starts game
- 🔒 **Local-only credentials** — Stored in Windows Credential Manager (DPAPI), no cloud
- 🎮 **Valorant + LoL** — Both games supported with region selection
- 🎨 **Minimal tray-native UI** — #303030 / #612E78 theme, feels like Windows 11
- 📦 **Portable .exe** — No installer, no admin rights, runs from anywhere

## Screenshots

*(Add screenshots here)*

## Download

Latest release: [GitHub Releases](https://github.com/yourusername/swiftriot/releases)

## Usage

1. Download `SwiftRiot.exe` from releases
2. Run it — appears in system tray (bottom-right)
3. Click tray icon → "Add account" → enter label, email, password, pick game/region
4. Click any account to switch and launch that game

## Building from Source

### Prerequisites

- Node.js 18+
- Rust 1.75+
- Tauri CLI: `cargo install tauri-cli`

### Build

```bash
cd swiftriot
npm install
npm run tauri:build
```

Output: `src-tauri/target/release/bundle/msi/` or portable `.exe` in `src-tauri/target/release/`

## Architecture

- **Frontend**: React 18 + TypeScript + Vite
- **Backend**: Rust + Tauri 2
- **Storage**: Windows Credential Manager via DPAPI
- **Automation**: Windows UI Automation (SendInput) for Riot Client login

## Security

- Credentials encrypted in Windows Credential Manager
- No network requests, no telemetry, no accounts
- Open source — audit the code yourself

## Known Limitations

- Windows only (macOS/Linux not supported)
- Requires Riot Client installed in default location
- 2FA must be handled manually (app types password only)
- SmartScreen warning on first run (unsigned)

## License

MIT — free forever, build audience first

## Contributing

Issues and PRs welcome. See `CONTRIBUTING.md` for guidelines.