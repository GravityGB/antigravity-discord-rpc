# Antigravity Discord RPC

A lightweight, zero-dependency **Discord Rich Presence** system tray application for **Google Antigravity App** on Windows.

Built as a native `.NET Framework` Windows GUI app (`WinExe`), it runs completely silently in the background with **no CMD or Windows Terminal window**, and includes a sleek dark-mode **Control Panel** when you click the tray icon.

## Features

- **No Console Window:** Runs silently in the Windows System Tray (`WinExe`).
- **Interactive Control Panel UI:**
  - **Left-click** the tray icon to open the dark Control Panel right above the taskbar.
  - Live Discord status preview and one-click **Turn RPC On / Off** toggle.
  - **Privacy Toggles (saved automatically):**
    - **Show Project Name** — toggle between showing `Project: <Project Name>` or keeping it private (`Working on a project`).
    - **Show Conversation Name** — toggle between showing `Chat: <Conversation Title>` or keeping your conversation titles private.
  - **Start with Windows** toggle directly in the UI.
  - Right-click the tray icon anytime for a quick context menu.
- **Live Project Rename Detection:** Automatically picks up newly created or renamed Antigravity projects without restarting.
- **Smart Activity & Idle Detection:**
  - Tracks live typing/interaction inside Antigravity as well as user chat and AI agent activity, so Home Screen and active sessions never prematurely show `Idling...`.
  - Automatically switches to **`Idling...`** (with a custom sleeping animation) after **5 minutes** of inactivity across all views.
- **Zero External Dependencies:** Compiles in ~1 second using Windows' built-in C# compiler (`csc.exe`) — no Node.js, Python, or Visual Studio required.

## Requirements

- Windows 10 / 11
- Discord Desktop App (running locally)
- Google Antigravity App

## Quick Start

### Option 1: Run directly
Double-click `AntigravityRPC.exe`. An **A** icon will appear in your Windows System Tray (bottom-right taskbar). Left-click it to open the Control Panel.

### Option 2: Build from source
Double-click `build.bat` (or run it in PowerShell / Command Prompt) to compile `AntigravityRPC.cs` into `AntigravityRPC.exe` using Windows' built-in `.NET Framework 4.x` compiler:

```bat
build.bat
```

## Customization

Open `AntigravityRPC.cs` and edit:
- `ClientId` — Discord Application Client ID (default: `1579529336346771537` for `Antigravity`).
- `IdleThresholdMinutes` — Minutes of inactivity before switching to `Idling...` (default: `5.0`).
- `ImgWork`, `ImgFloat`, `ImgSleep` — Custom animated GIF icon URLs.

Then run `build.bat` to rebuild `AntigravityRPC.exe`.

## License

MIT License — see [LICENSE](LICENSE).
