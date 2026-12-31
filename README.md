# Fanet Launcher

[![CI](https://github.com/nureinhuhn/Fanet-Launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/nureinhuhn/Fanet-Launcher/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/nureinhuhn/Fanet-Launcher)](https://github.com/nureinhuhn/Fanet-Launcher/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Releases](https://github.com/nureinhuhn/Fanet-Launcher/releases) | [Security Policy](SECURITY.md) | [Release Workflow](.github/workflows/release.yml)

Fanet Launcher is a desktop Minecraft launcher and local server manager built with Tauri 2, Rust, and Svelte 5. Instead of switching between separate instance managers, mod sites, and terminal scripts, you can configure modded profiles, install content, and run local servers from a single interface.

## What Works Today

- **Isolated Vanilla, Fabric, and Forge instances** — Create, edit, duplicate, and launch per-profile game directories with Mojang version manifest resolution, SHA-1 verified downloads, Java detection, world `.zip` backups, `.mrpack` import/export, and profile import from existing launchers (Modrinth App, CurseForge, Prism, MultiMC, ATLauncher, Official).
- **Unified Modrinth and CurseForge browsing** — Search mods, modpacks, resource packs, data packs, and shaders without entering personal API keys, inspect descriptions and filterable version tables, and install files directly into any instance (including one-click Iris + Sodium setup for Fabric).
- **Built-in local server manager** — Download and run local Paper, Vanilla, Fabric, or Forge servers with system-RAM-capped allocation, EULA and `server.properties` editing, live console/chat, file management, and live RAM/CPU/player metrics.

## Resource Usage

Windows Task Manager snapshots comparing collapsed background/idle rows (no game running):

| Launcher | Snapshot |
|---|---|
| **Fanet Launcher** | ![Fanet Launcher Task Manager usage](.github/assets/task-manager-fanet.png) |
| **Modrinth App** | ![Modrinth App Task Manager usage](.github/assets/task-manager-modrinth.png) |

*Caption: Single-row Task Manager views can under-report WebView2 child processes. The full process-tree measurements below include the Rust host process and all `msedgewebview2.exe` sub-processes.*

### Process-Tree Memory Measurements (`v0.1.4`, Windows 11 Build 26200, 8 GB RAM)

| State | Rust Host (`fanet-launcher.exe`) | WebView2 Sub-Processes (6 procs) | Combined Total (Host + WebView2) |
|---|---|---|---|
| **Open & idle (Library view, no game running)** | 30.9 MB WS / 4.2 MB Private | 303.8 MB WS / 119.8 MB Private | **334.7 MB WS / 124.0 MB Private** |
| **Hidden to tray (Efficiency Mode + WebView2 `LOW`)** | 0.8 MB WS / 4.2 MB Private | 219.6 MB WS / 114.9 MB Private | **220.4 MB WS / 119.1 MB Private** |
| **Minecraft running (launcher hidden to tray)** | ~0.8 MB WS / 4.2 MB Private | ~219.6 MB WS / 114.9 MB Private | **~220.4 MB WS / 119.1 MB Private** *(excludes Minecraft JVM)* |

*`WS` = Working Set (includes shared OS/WebView2 DLLs); `Private` = Private Bytes. Values vary by hardware, installed profiles, WebView2 runtime version, and OS memory pressure.*

How memory stays bounded:
- Closing to tray activates Windows Efficiency Mode (EcoQoS + idle priority + working-set trim) on the Rust host and switches WebView2 to `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW` (restored to `NORMAL` when reopened).
- Heavy views (`Skin` with Three.js/`skinview3d`, `Mods` with `marked`/`DOMPurify`, `Server`, `Settings`, `Instance`, `SetupWizard`) are lazy-loaded on demand, keeping the initial entry JS bundle at `55.0 kB` (`16.0 kB` gzip).

## Installation

Download the latest Windows x64 installer (`.exe` NSIS or `.msi`) from the [Releases](https://github.com/nureinhuhn/Fanet-Launcher/releases) page. Official releases starting from `v0.1.4` are compiled automatically on GitHub Actions (`windows-latest`) with `SHA256SUMS.txt` and build provenance attestations.

### Verify Downloads

Compare the downloaded installer hash against `SHA256SUMS.txt` from the release page (Windows PowerShell):

```powershell
Get-FileHash .\Fanet.Launcher_*_x64-setup.exe -Algorithm SHA256
```

You can also verify the GitHub Actions build provenance attestation:

```powershell
gh attestation verify .\Fanet.Launcher_*_x64-setup.exe --repo nureinhuhn/Fanet-Launcher
```

See [SECURITY.md](SECURITY.md) for credential storage details, external endpoints, and vulnerability reporting.

> [!IMPORTANT]
> **Windows SmartScreen notice:** Release binaries are not yet Authenticode code-signed, so Windows Defender SmartScreen may display an "Unknown publisher" warning on first run. Click **More info** -> **Run anyway** after verifying the checksum/attestation above, or compile the launcher yourself using the [Build From Source](#build-from-source) steps below.

## Tech Stack

| Layer | Technologies |
|---|---|
| Desktop Runtime | Tauri 2 |
| Backend | Rust, Tokio, Reqwest, Serde, Sysinfo, Keyring |
| Frontend | Svelte 5, SvelteKit, Vite 8, Tailwind CSS 4 |
| 3D Skin Preview | skinview3d, Three.js (lazy-loaded) |

## Prerequisites

- [Node.js](https://nodejs.org/) (LTS, 22+)
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/) (on Windows: Microsoft C++ Build Tools and WebView2)

## Build From Source

To run or package the launcher locally:

```bash
git clone https://github.com/nureinhuhn/Fanet-Launcher.git
cd Fanet-Launcher
npm install
npm run tauri dev
```

To build platform installers:

```bash
npm run tauri build
```

## Project Structure

```text
Fanet-Launcher/
├── .github/
│   ├── assets/              # README snapshots
│   └── workflows/           # CI checks (ci.yml) and automated tag releases (release.yml)
├── src/
│   ├── lib/
│   │   ├── components/      # UI components (TopBar, Sidebar, ModDetail, CreateServer, SkinViewer, etc.)
│   │   ├── i18n/            # Localization dictionaries (en, tr, de, es)
│   │   ├── views/           # Main views (Library, Instance, Mods, Server, Skin, Screenshots, Settings)
│   │   └── stores.js        # Frontend state and Tauri IPC wrappers
│   └── routes/              # SvelteKit entry layout and lazy-loading shell
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs           # Tauri command registration and profile persistence
│   │   ├── auth.rs          # Microsoft OAuth and OS keyring storage
│   │   ├── minecraft.rs     # Manifest resolution, downloads, SHA-1 verification, natives
│   │   ├── loader.rs        # Fabric and Forge loader installation
│   │   ├── launcher.rs      # JVM launch, process monitoring, crash detection
│   │   ├── launcher_import.rs # External launcher profile scanner and importer
│   │   ├── instance.rs      # Per-instance mods, files, worlds, backups, screenshots
│   │   ├── modsearch.rs     # Modrinth and CurseForge search, details, versions, and downloads
│   │   ├── mrpack.rs        # .mrpack import and export
│   │   ├── server.rs        # Local server lifecycle, console streaming, system RAM, metrics
│   │   ├── java.rs          # Java detection and provisioning
│   │   ├── skins.rs         # Local skin library and Mojang upload
│   │   ├── settings.rs      # Persistent launcher settings
│   │   └── tray.rs          # System tray, Windows Efficiency Mode, WebView2 memory target
│   ├── capabilities/        # Tauri capability definitions
│   ├── Cargo.toml           # Rust dependencies and release profile
│   └── tauri.conf.json      # Window, CSP, and bundle configuration
├── SECURITY.md              # Security architecture, verification steps, vulnerability reporting
└── static/                  # Static assets
```

## Data Storage

Application data is stored under the user's app data directory:

- **Windows:** `%APPDATA%\fanet\`
  - `profiles.json` and `settings.json`
  - `instances/` — Per-profile game directories (`mods/`, `saves/`, `logs/`, `screenshots/`)
  - `versions/`, `libraries/`, `assets/` — Shared Minecraft runtime files
  - `backups/` — World backup archives
  - `servers/` — Local server instances
