# Security Policy

## Supported Versions

Only the latest release on the `main` branch receives security fixes.

| Version | Supported |
| --- | --- |
| Latest (`0.1.x`) | Yes |
| Older tags | No |

## Reporting a Vulnerability

If you discover a security issue (for example, credential leakage, unsafe file extraction, or command/path traversal):

1. Open a private vulnerability report via GitHub Security Advisories on [nureinhuhn/Fanet-Launcher](https://github.com/nureinhuhn/Fanet-Launcher/security/advisories/new).
2. Include reproduction steps, affected version, and OS details.
3. Please avoid posting exploit details in public issues until a fix is released.

## Security Architecture

### Credential Storage
- Microsoft and Minecraft authentication tokens are stored exclusively in the operating system's native credential store (`Windows Credential Manager` via `keyring` `windows-native`, macOS Keychain, or Linux Secret Service).
- Tokens are never written to browser `localStorage` or plaintext files under `%APPDATA%\fanet\`.
- Local profile metadata (`profiles.json`, `settings.json`) stores only non-secret display names, UUIDs, and launcher configuration.

### Network Endpoints
Fanet Launcher only contacts the following external services when triggered by user actions:
- **Microsoft / Xbox Live / Minecraft Services** (`login.live.com`, `user.auth.xboxlive.com`, `xsts.auth.xboxlive.com`, `api.minecraftservices.com`) — Microsoft account sign-in and skin uploads.
- **Mojang / Fabric / Forge / PaperMC / Adoptium** — Game version manifests, game assets/libraries (SHA-1 verified), loader installers, Java runtimes, and server jars.
- **Modrinth API** (`api.modrinth.com`, `cdn.modrinth.com`) — Mod/modpack/shader search and downloads.
- **CurseForge Metadata Proxy** (`curseforge.faknet-business.workers.dev`) — Read-only Cloudflare Worker proxy used strictly to forward public CurseForge search/version metadata queries without exposing a personal API key in the binary. No account credentials, tokens, or personal files are ever sent to this endpoint.
- **mc-heads.net** — Public 2D Minecraft avatar thumbnails rendered in the account menu.

### File & Import Boundaries
- Minecraft game downloads are verified against Mojang SHA-1 hashes before use.
- `.mrpack` imports validate archive paths against path traversal and enforce allowed download hosts.
- External launcher profile imports copy only user game content (`mods`, `saves`, `config`, `resourcepacks`, `shaderpacks`, `screenshots`, `datapacks`, `options.txt`, `servers.dat`), skipping symbolic links and never reading other launchers' credential databases.

## Verifying Releases

All official releases starting from `v0.1.4` are built directly on GitHub-hosted runners via [`.github/workflows/release.yml`](.github/workflows/release.yml) and include both `SHA256SUMS.txt` and GitHub build provenance attestations.

### 1. Check SHA-256 Checksum (Windows PowerShell)

```powershell
Get-FileHash .\Fanet.Launcher_*_x64-setup.exe -Algorithm SHA256
```

Compare the output hash against the matching entry in `SHA256SUMS.txt` attached to the GitHub Release.

### 2. Verify GitHub Build Provenance

```powershell
gh attestation verify .\Fanet.Launcher_*_x64-setup.exe --repo nureinhuhn/Fanet-Launcher
```

### Windows SmartScreen Notice

Release installers are currently not Authenticode code-signed, so Windows Defender SmartScreen may display an "Unknown publisher" warning on first launch. Verifying the SHA-256 checksum and GitHub build provenance attestation confirms the installer was compiled directly from this public repository without local modification.
