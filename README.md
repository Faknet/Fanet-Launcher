# Fanet Launcher

A lightweight, open-source Minecraft launcher and local server manager built with **Tauri 2**, **Rust**, and **Svelte 5**.

## Features

- **Instance Management** -- Create, edit, duplicate, and delete isolated Minecraft instances for Vanilla, Fabric, and Forge. Tracks playtime and supports direct server quick-join.
- **Game Installation and Launching** -- Fetches Mojang version manifests (releases and snapshots), downloads client JARs, libraries, natives, and assets with SHA1 verification and mirror fallback, detects or provisions compatible Java runtimes, and classifies crash logs.
- **Authentication** -- Supports Microsoft OAuth sign-in (with legacy code fallback) using OS keyring storage, as well as offline play.
- **Mods and Modpacks** -- Browse and install mods, modpacks, resource packs, data packs, and shaders via Modrinth. Includes one-click Iris + Sodium shader setup, `.mrpack` import/export, and per-instance mod enable/disable management.
- **Local Server Manager** -- Download, configure, and run local Paper, Vanilla, Fabric, and Forge servers with EULA handling, `server.properties` configuration, 64x64 icon normalization, live console output, command input, file management, and live RAM/CPU/player metrics.
- **Worlds, Skins, and Screenshots** -- Create, rename, delete, back up, restore, and export worlds as `.zip` archives; preview and manage skins in 3D; browse screenshots across all instances.
- **Interface and Localization** -- Custom frameless window with Dark and OLED themes, localized in English, Turkish, German, and Spanish.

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

## Getting Started

```bash
git clone https://github.com/Faknet/Fanet-Launcher.git
cd Fanet-Launcher
npm install
npm run tauri dev
```

## Scripts

| Command | Description |
|---|---|
| `npm run tauri dev` | Start the Vite dev server and launch the Tauri desktop window |
| `npm run build` | Build the static frontend bundle into `build/` |
| `npm run check` | Run `svelte-check` against `jsconfig.json` |
| `npm run tauri build` | Compile the release binary and platform installers (MSI / NSIS on Windows) |

## Project Structure

```text
Fanet-Launcher/
├── src/
│   ├── lib/
│   │   ├── components/      # Reusable UI components (TopBar, Sidebar, ModDetail, SkinViewer, etc.)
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
│   │   ├── modsearch.rs     # Modrinth / CurseForge search and downloads
│   │   ├── mrpack.rs        # .mrpack import and export
│   │   ├── server.rs        # Local server lifecycle, console streaming, metrics
│   │   ├── java.rs          # Java detection and provisioning
│   │   ├── skins.rs         # Local skin library and Mojang upload
│   │   └── settings.rs      # Persistent launcher settings
│   ├── capabilities/        # Tauri capability definitions
│   ├── Cargo.toml           # Rust dependencies and release profile
│   └── tauri.conf.json      # Window, CSP, and bundle configuration
└── static/                  # Static assets
```

## Data Storage

Application data is stored outside the repository under the user's app data directory:

- **Windows:** `%APPDATA%\fanet\`
  - `profiles.json` and `settings.json`
  - `instances/` -- Per-profile game directories (`mods/`, `saves/`, `logs/`, `screenshots/`, etc.)
  - `versions/`, `libraries/`, `assets/` -- Shared Minecraft runtime files
  - `backups/` -- World backup archives
  - `servers/` -- Local server instances

## License

This project is licensed under the [MIT License](package.json).