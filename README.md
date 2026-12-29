# Fanet Launcher

Fanet Launcher is a desktop Minecraft launcher and local server manager built with Tauri 2, Rust, and Svelte 5. Instead of switching between separate instance managers, mod sites, and terminal scripts, you can configure modded profiles, install content, and run local servers from a single interface.

## What Works Today

- **Isolated Vanilla, Fabric, and Forge instances** — Create, edit, duplicate, and launch per-profile game directories with Mojang version manifest resolution, SHA1-verified downloads, Java detection, world `.zip` backups, and `.mrpack` import/export.
- **Unified Modrinth and CurseForge browsing** — Search mods, modpacks, resource packs, data packs, and shaders without entering personal API keys, inspect descriptions and filterable version tables, and install files directly into any instance (including one-click Iris + Sodium setup for Fabric).
- **Built-in local server manager** — Download and run local Paper, Vanilla, Fabric, or Forge servers with system-RAM-capped allocation, EULA and `server.properties` editing, live console/chat, file management, and live RAM/CPU/player metrics.

## Resource Usage

Windows Task Manager snapshots comparing background/idle resource usage (CPU, Memory, Disk, Network):

| Launcher | Snapshot |
|---|---|
| **Fanet Launcher** | ![Fanet Launcher Task Manager usage](.github/assets/task-manager-fanet.png) |
| **Modrinth App** | ![Modrinth App Task Manager usage](.github/assets/task-manager-modrinth.png) |

*Values vary by hardware, active state, and OS version.*

## Installation

Download the latest Windows x64 installer (`Fanet.Launcher_*_x64-setup.exe`) from the [Releases](https://github.com/nureinhuhn/Fanet-Launcher/releases) page.

> [!IMPORTANT]
> **Windows SmartScreen notice:** Release binaries are not yet code-signed, so Windows Defender SmartScreen may display an "Unknown publisher" warning on first run. Click **More info** -> **Run anyway** to continue, or compile the launcher yourself using the [Build From Source](#build-from-source) steps below.

## Tech Stack

| Layer | Technologies |
|---|---|
| Desktop Runtime | Tauri 2 |
| Backend | Rust, Tokio, Reqwest, Serde, Sysinfo, Keyring |
| Frontend | Svelte 5, SvelteKit, Vite 8, Tailwind CSS 4 |
| 3D Skin Preview | skinview3d, Three.js |

## Prerequisites

- [Node.js](https://nodejs.org/) (LTS)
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
├── src/
│   ├── lib/
│   │   ├── components/      # UI components (TopBar, Sidebar, ModDetail, CreateServer, SkinViewer, etc.)
│   │   ├── i18n/            # Localization dictionaries (en, tr, de, es)
│   │   ├── views/           # Main views (Library, Instance, Mods, Server, Skin, Screenshots, Settings)
│   │   └── stores.js        # Frontend state and Tauri IPC wrappers
│   └── routes/              # SvelteKit entry layout and page
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs           # Tauri command registration and profile persistence
│   │   ├── auth.rs          # Microsoft OAuth and keyring storage
│   │   ├── minecraft.rs     # Manifest resolution, downloads, SHA1 verification, natives
│   │   ├── loader.rs        # Fabric and Forge loader installation
│   │   ├── launcher.rs      # JVM launch, process monitoring, crash detection
│   │   ├── instance.rs      # Per-instance mods, files, worlds, backups, screenshots
│   │   ├── modsearch.rs     # Modrinth and CurseForge search, details, versions, and downloads
│   │   ├── mrpack.rs        # .mrpack import and export
│   │   ├── server.rs        # Local server lifecycle, console streaming, system RAM, metrics
│   │   ├── java.rs          # Java detection and provisioning
│   │   ├── skins.rs         # Local skin library and Mojang upload
│   │   └── settings.rs      # Persistent launcher settings
│   ├── capabilities/        # Tauri capability definitions
│   ├── Cargo.toml           # Rust dependencies and release profile
│   └── tauri.conf.json      # Window, CSP, and bundle configuration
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
