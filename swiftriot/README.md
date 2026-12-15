# SwiftRiot

Fast Windows system-tray Riot account switcher with encrypted credentials, one-click login for Valorant/LoL/TFT, and automatic local rank syncing.

## Features

- **System-tray popup** — Launches from the Windows tray above the taskbar and hides automatically when clicking outside or after login completes.
- **One-click account switching** — Supports launching **Riot Client**, **Valorant**, **League of Legends**, or **Teamfight Tactics** while preserving Riot `tdid` session files to minimize email OTP prompts.
- **Foreground & background auto-fill** — Uses `SendInput` when Riot Client is focused and falls back to Windows UI Automation (`IUIAutomationValuePattern` + `IUIAutomationInvokePattern`) if Riot Client loses focus.
- **Local-only credential storage** — Passwords are encrypted locally with Windows DPAPI (`CryptProtectData`) and never sent to any external server.
- **Automatic local rank syncing** — Reads Valorant and League of Legends ranks directly from the local Riot Client & LCU APIs with rank badge icons and no Riot developer API key required.
- **Customizable OLED theme** — Preset accent colors plus a hex color picker that updates the UI and system tray icon live, Windows startup toggle, and customizable card details.

## Building from Source

### Prerequisites

- Windows 10 / 11
- Node.js 18+
- Rust toolchain (stable)

### Build

```bash
cd swiftriot
npm install
npm run tauri:build
```

Outputs are written to `swiftriot/src-tauri/target/release/swiftriot.exe` and installers under `swiftriot/src-tauri/target/release/bundle/`.

## Architecture

- **Frontend**: React 18, TypeScript, Vite (`swiftriot/src/`)
- **Backend**: Rust, Tauri 2 (`swiftriot/src-tauri/src/`)
- **Security**: Windows DPAPI encrypted local store (`accounts.json` in `%APPDATA%\com.swiftriot.app`)

## Repository

- Source: [pynnkss/SwiftRiot](https://github.com/pynnkss/SwiftRiot)
