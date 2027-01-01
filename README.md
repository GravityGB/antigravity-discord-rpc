# Antigravity Discord RPC

A lightweight, zero-dependency **Discord Rich Presence** system tray application for **Google Antigravity App** on Windows — available in **two native editions**: **C# (.NET Framework 4.x)** and **100% Pure Rust (Win32)**.

Both editions run completely silently in the background with **no CMD or Windows Terminal window**, share the exact same dark-mode **Control Panel UI**, and maintain full feature & `settings.ini` parity.

## Choose Your Edition

| Edition | Binary | Size | Runtime Required | Dependencies | Build Tool |
|---|---|---|---|---|---|
| **C# Edition** | `AntigravityRPC.exe` | ~35 KB | .NET Framework 4.x (built into Windows 10/11) | Zero external packages | Built-in `csc.exe` (`build.bat`) |
| **Rust Edition** | `AntigravityRPC-Rust.exe` | ~375 KB | None (100% standalone native Win32) | Zero external crates | Rust / Cargo (`rust\build.bat`) |

> **Note:** Both editions use the same single-instance mutex (`Global\AntigravityDiscordRPC_TrayApp`), so you only need to run one edition at a time.

## Features

- **No Console Window:** Runs silently in the Windows System Tray.
- **Interactive Dark-Mode Control Panel UI:**
  - **Left-click** the tray icon to open the dark Control Panel right above the taskbar.
  - Live Discord status preview and one-click **Turn RPC On / Off** toggle.
  - **Privacy Toggles (saved automatically in `settings.ini`):**
    - **Show Project Name** — toggle between showing `Project: <Project Name>` or keeping it private (`Working on a project`).
    - **Show Conversation Name** — toggle between showing `Chat: <Conversation Title>` or keeping your conversation titles private.
  - **Start with Windows** toggle directly in the UI.
  - Right-click the tray icon anytime for a quick context menu.
- **Live Project & Rename Detection:** Automatically picks up newly created, active, or renamed Antigravity projects (including truncated window titles and SQLite WAL updates) without restarting.
- **Smart Activity & Idle Detection:**
  - Tracks live typing/interaction inside Antigravity as well as user chat and AI agent activity, so Home Screen and active sessions never prematurely show `Idling...`.
  - Automatically switches to **`Idling...`** (with a custom sleeping animation) after **5 minutes** of inactivity across all views.

## Requirements

- Windows 10 / 11 (64-bit)
- Discord Desktop App (running locally)
- Google Antigravity App

## Quick Start

### Option 1: Download a Prebuilt Release
Grab either the **C# Edition** (`AntigravityRPC.exe`) or the **Rust Edition** (`AntigravityRPC-Rust.exe`) from the [Releases](https://github.com/GravityGB/antigravity-discord-rpc/releases) page and double-click it. An **A** icon will appear in your Windows System Tray (bottom-right taskbar). Left-click it to open the Control Panel.

### Option 2: Build C# Edition from Source
Double-click `build.bat` (or run it in PowerShell / Command Prompt) to compile `AntigravityRPC.cs` using Windows' built-in `.NET Framework 4.x` compiler:

```bat
build.bat
```

### Option 3: Build Rust Edition from Source
Requires the [Rust toolchain](https://rustup.rs/). Double-click `rust\build.bat` (or run it from terminal) to compile the zero-crate native Win32 binary:

```bat
rust\build.bat
```

## Customization

Edit `AntigravityRPC.cs` (C# Edition) or `rust/src/discord.rs` & `rust/src/detector.rs` (Rust Edition) to customize:
- `ClientId` / `CLIENT_ID` — Discord Application Client ID (default: `1579529336346771537` for `Antigravity`).
- `IdleThresholdMinutes` / `IDLE_THRESHOLD_MINUTES` — Minutes of inactivity before switching to `Idling...` (default: `5.0`).
- `ImgWork`, `ImgFloat`, `ImgSleep` — Custom animated GIF icon URLs.

Then rebuild using `build.bat` (C#) or `rust\build.bat` (Rust).

## License

MIT License — see [LICENSE](LICENSE).
