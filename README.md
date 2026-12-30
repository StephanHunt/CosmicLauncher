<div align="center">

<img src=".github/assets/cosmiclauncher-banner.png" alt="CosmicLauncher" width="100%" />

<br /><br />

![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20%C2%B7%20macOS-1A85FF?style=flat-square&labelColor=16181D)
![Rust](https://img.shields.io/badge/Rust-Edition%202021-2A2D34?style=flat-square&labelColor=16181D)
![UI](https://img.shields.io/badge/UI-eframe%20%2F%20egui%20Native-1A85FF?style=flat-square&labelColor=16181D)
![Version](https://img.shields.io/badge/Version-1.0.0-2A2D34?style=flat-square&labelColor=16181D)
![License](https://img.shields.io/badge/License-MIT-1A85FF?style=flat-square&labelColor=16181D)

<p>
  <strong>The native Rust hub to install, verify, update, and launch every Cosmic desktop app.</strong><br />
  <sub>One lightweight control center for <strong>Febre</strong>, <strong>CosmicFiles</strong>, and <strong>Zentra</strong> — strict SHA-256 verification, atomic switching, zero Electron bloat, zero telemetry.</sub>
</p>

<p>
  <a href="https://cosmiclauncher.febrix.workers.dev">Web Hub</a> &nbsp;•&nbsp;
  <a href="#core-capabilities">Capabilities</a> &nbsp;•&nbsp;
  <a href="#release-binaries">Binaries</a> &nbsp;•&nbsp;
  <a href="#architecture">Architecture</a> &nbsp;•&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a> &nbsp;•&nbsp;
  <a href="#build-from-source">Build</a> &nbsp;•&nbsp;
  <a href="#installation">Install</a> &nbsp;•&nbsp;
  <a href="#license">License</a>
</p>

<br />

<img src=".github/assets/ui-preview.jpg" alt="CosmicLauncher v1.0.0 — Native Desktop Hub UI Preview" width="100%" />

</div>

<img src=".github/assets/divider.svg" alt="" width="100%" />

## Core Capabilities

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>One-Click Install &amp; Updates</strong><br />
      <sub>Syncs live from the <a href="https://cosmiclauncher.febrix.workers.dev/api/apps">CosmicLauncher Web Hub</a> (<code>ETag</code> caching) with automatic direct fallback to GitHub Releases and background update checks.</sub>
    </td>
    <td width="50%" valign="top">
      <strong>Strict SHA-256 Integrity</strong><br />
      <sub>Enforces HTTPS host allowlists (including every redirect hop), streaming SHA-256 verification before extraction, and Zip Slip / symlink-escape protection for <code>.zip</code> and <code>.tar.gz</code> bundles.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Atomic Switch &amp; 1-Click Rollback</strong><br />
      <sub>Extracts every release into its own versioned folder and atomically swaps <code>current.json</code> — no admin rights needed, and previous versions stay ready for instant rollback.</sub>
    </td>
    <td width="50%" valign="top">
      <strong>100% Native Rust UI</strong><br />
      <sub>Sharp Obsidian + Pastel Blue monospace interface built with <code>eframe</code>/<code>egui</code> and a single non-blocking <code>Tokio</code> runtime for instant startup and minimal RAM footprint.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Downloads Queue &amp; Self-Update</strong><br />
      <sub>Live transfer drawer with speed, progress %, cancel tokens, unsigned-artifact confirmation gate, and built-in <code>UPDATE LAUNCHER</code> self-update support.</sub>
    </td>
    <td width="50%" valign="top">
      <strong>Offline-Resilient &amp; Portable</strong><br />
      <sub>Caches catalog JSON and app icons locally in SQLite WAL (<code>launcher.db</code>) so installed apps keep launching offline, and supports self-contained mode via <code>portable.flag</code>.</sub>
    </td>
  </tr>
</table>

<img src=".github/assets/divider.svg" alt="" width="100%" />

## Release Binaries

Download the latest verified release from [GitHub Releases (`v1.0`)](https://github.com/StephanHunt/CosmicLauncher/releases/tag/v1.0) or the [CosmicLauncher Web Hub](https://cosmiclauncher.febrix.workers.dev/download):

| File | Size | SHA-256 | Role |
| :--- | :--- | :--- | :--- |
| `CosmicLauncher-v1.0-win64.zip` | 5.29 MB | `68b578d59227ded62da2e3f38c721438777442762d1d650036ef602e127974b5` | Recommended portable bundle (`cosmiclauncher.exe` + `assets/`) |
| `cosmiclauncher.exe` | 11.75 MB | `dd6a1d6b4aa786bff0fc8f62a6207145c3f2cccebb47b1a8d49ea17ca4c5fffc` | Standalone Windows x64 executable |
| `SHA256SUMS.txt` | 183 B | `b710b0f7400b8d361c5e60ae067b17068a2d7716fc19b4354f5fcc3aefa23dad` | Official SHA-256 checksum manifest |

<img src=".github/assets/divider.svg" alt="" width="100%" />

## Architecture

Clean Architecture with strict layer separation and zero `.unwrap()` / `.expect()` in production paths:

```text
CosmicLauncher/
├── Cargo.toml
├── build.rs                       # Embeds icon & Windows VersionInfo via winresource
├── assets/
│   ├── cosmiclauncher.ico
│   └── cosmiclauncher.png
├── scripts/
│   ├── build-windows.ps1          # Release build, .zip bundle & SHA256SUMS.txt
│   └── build-macos.sh             # macOS .app bundle, .tar.gz & SHA-256
├── installer/
│   └── cosmiclauncher.iss         # Optional Inno Setup script (Windows)
├── tests/
│   └── core_tests.rs              # Catalog, SHA-256, allowlist, Zip Slip, semver & rollback tests
└── src/
    ├── main.rs                    # Composition root (single Tokio runtime + eframe)
    ├── lib.rs
    ├── domain/                    # Entities, enums, LauncherError & port traits
    ├── application/               # Coordinator, catalog sync, install, update, launch & self-update
    ├── infrastructure/            # Hub/GitHub clients, HTTPS downloader, SHA-256, archive, SQLite, OS
    └── presentation/              # Obsidian theme, widgets, Library/Downloads/Updates/Settings & modals
```

<img src=".github/assets/divider.svg" alt="" width="100%" />

## Keyboard Shortcuts

| Shortcut (Windows / macOS) | Action |
| :--- | :--- |
| `Ctrl+K` / `Cmd+K` | Open Quick App Switcher |
| `Ctrl+U` / `Cmd+U` | Check for updates across all apps |
| `Ctrl+Enter` / `Cmd+Enter` | Launch or install the selected app |
| `Ctrl+,` / `Cmd+,` | Open Launcher Settings |
| `Ctrl+L` / `Cmd+L` | Expand or collapse Activity Console |
| `Esc` | Close active modal or dialog |

<img src=".github/assets/divider.svg" alt="" width="100%" />

## Build from Source

### Prerequisites

- **OS:** Windows 10 / Windows 11 (x64) or macOS (Apple Silicon / Intel)
- **Toolchain:** Rust toolchain (`edition = "2021"`)
- **Windows Build Tools:** Visual Studio 2022 Build Tools (*Desktop development with C++*) + Windows SDK

### Commands

```powershell
# Format, lint, and run unit tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build release binary
cargo build --release

# Or package Windows .zip + standalone .exe + SHA256SUMS.txt
.\scripts\build-windows.ps1 -Tag "v1.0"
```

Compiled binaries are emitted to `target\release\` and packaged archives to `dist\`.

<img src=".github/assets/divider.svg" alt="" width="100%" />

## Installation

1. Download **`CosmicLauncher-v1.0-win64.zip`** (recommended) or **`cosmiclauncher.exe`** from [Releases](https://github.com/StephanHunt/CosmicLauncher/releases/tag/v1.0).
2. Verify its integrity:
   ```powershell
   Get-FileHash .\CosmicLauncher-v1.0-win64.zip -Algorithm SHA256
   ```
3. Extract into a permanent folder (e.g. `%LOCALAPPDATA%\Programs\CosmicLauncher`) and launch `cosmiclauncher.exe`.

Managed apps, cache, logs, and `launcher.db` are stored in `%LOCALAPPDATA%\CosmicLauncher\` on Windows and `~/Library/Application Support/CosmicLauncher/` on macOS.

> [!TIP]
> Create an empty `portable.flag` file beside `cosmiclauncher.exe` (or toggle **Portable mode** in **Settings**) to keep all managed apps, cache, and database files inside `<exe_dir>\data\`.

<img src=".github/assets/divider.svg" alt="" width="100%" />

## License

Licensed under the **MIT License** — Copyright © 2026 [StephanHunt](https://github.com/StephanHunt). See [LICENSE](LICENSE) for full text.
