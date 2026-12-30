use crate::domain::entities::{AppCommandDoc, AppDocs, AppEntry, AppFeature};
use crate::domain::enums::{AppStatus, OsPlatform};

pub fn default_seed_catalog() -> Vec<AppEntry> {
    vec![
        AppEntry {
            slug: "cosmiclauncher".to_string(),
            name: "CosmicLauncher".to_string(),
            tagline: "The native Rust hub to install, verify, update, and launch every Cosmic app."
                .to_string(),
            description: "CosmicLauncher is your single desktop control center for the entire suite. Built 100% in Rust for Windows 10/11 and macOS, it handles one-click installation, automatic background updates, SHA-256 checksum verification, and instant launching for Febre, CosmicFiles, and Zentra.".to_string(),
            category: "Launcher".to_string(),
            status: AppStatus::Available,
            icon: "/assets/cosmiclauncher.png".to_string(),
            tech_stack: "100% Rust".to_string(),
            platforms: vec![OsPlatform::Windows],
            github_repo: "StephanHunt/CosmicLauncher".to_string(),
            featured: true,
            sort_order: 1,
            features: vec![
                AppFeature {
                    title: "Automatic Install & Updates".to_string(),
                    description: "Install any Cosmic app with one click and keep every binary up to date automatically from GitHub Releases with zero manual zip extraction.".to_string(),
                },
                AppFeature {
                    title: "SHA-256 Integrity Verification".to_string(),
                    description: "Every downloaded package is verified against its published SHA-256 hash before extraction or launch, guaranteeing untampered builds.".to_string(),
                },
                AppFeature {
                    title: "Central App Hub".to_string(),
                    description: "Browse, install, manage, and launch Febre, CosmicFiles, Zentra, and upcoming apps from a single sharp, keyboard-friendly window.".to_string(),
                },
                AppFeature {
                    title: "Native Rust Performance".to_string(),
                    description: "Zero Electron overhead and instant startup. Lightweight memory footprint designed to stay quietly ready on Windows 10/11 and macOS.".to_string(),
                },
                AppFeature {
                    title: "Release Channels & Rollbacks".to_string(),
                    description: "Switch cleanly between stable releases and beta tags per app, or revert immediately when you need a previous build.".to_string(),
                },
                AppFeature {
                    title: "Portable & Clean Uninstall".to_string(),
                    description: "Supports self-contained portable directories and leaves no stray files behind when updating or removing an application.".to_string(),
                },
            ],
            docs: AppDocs {
                intro: Some("CosmicLauncher v1.0 is available for Windows 10/11 (x64) with SHA-256 integrity checks, atomic current.json version switching, rollback, and direct GitHub Releases fallback.".to_string()),
                shortcuts: vec![
                    "Ctrl+K / Cmd+K — Open Quick App Switcher".to_string(),
                    "Ctrl+U / Cmd+U — Check for updates across all installed apps".to_string(),
                    "Ctrl+Enter / Cmd+Enter — Launch or install selected application".to_string(),
                    "Ctrl+, / Cmd+, — Open Launcher Settings".to_string(),
                    "Ctrl+L / Cmd+L — Expand or collapse Activity Console".to_string(),
                ],
                data_paths: vec![
                    "%LOCALAPPDATA%\\CosmicLauncher\\apps — Managed Windows installs".to_string(),
                    "~/Library/Application Support/CosmicLauncher/apps — Managed macOS installs".to_string(),
                    "portable.flag — Store all launcher data beside cosmiclauncher.exe".to_string(),
                ],
                build_cmd_windows: Some("git clone https://github.com/StephanHunt/CosmicLauncher.git\ncd CosmicLauncher\ncargo build --release".to_string()),
                build_cmd_macos: Some("git clone https://github.com/StephanHunt/CosmicLauncher.git\ncd CosmicLauncher\ncargo build --release".to_string()),
                ..Default::default()
            },
            releases: Vec::new(),
            latest_release: None,
            created_at: String::new(),
            updated_at: String::new(),
        },
        AppEntry {
            slug: "febre".to_string(),
            name: "Febre".to_string(),
            tagline: "Real-time voice & text AI assistant, native to your desktop.".to_string(),
            description: "A lightweight desktop AI assistant built 100% in Rust with eframe/egui and Tokio. Features real-time Gemini Live voice, screen/camera vision, multi-provider model gateway, persistent SQLite sessions and long-term memory, DPAPI secret vault, native Windows taskbar/single-instance integration, reminders, and MCP/plugin extensibility with explicit UI confirmation before sensitive actions.".to_string(),
            category: "AI Assistant".to_string(),
            status: AppStatus::Available,
            icon: "/assets/febre.png".to_string(),
            tech_stack: "100% Rust".to_string(),
            platforms: vec![OsPlatform::Windows],
            github_repo: "StephanHunt/Febre".to_string(),
            featured: true,
            sort_order: 2,
            features: vec![
                AppFeature {
                    title: "Real-time Voice & DSP".to_string(),
                    description: "Two-way Gemini Live WebSocket audio via cpal with 80 Hz high-pass filtering, 48 kHz to 16 kHz anti-aliasing resampling, echo guard, voice personas, and audio-synced streaming.".to_string(),
                },
                AppFeature {
                    title: "Unforgeable UI Confirm Gate & Secret Vault".to_string(),
                    description: "Terminal commands, file edits (unified diff preview + undo), clipboard writes, power controls, and AI vision requests wait for explicit UI approval, with Windows DPAPI secret storage.".to_string(),
                },
                AppFeature {
                    title: "Multi-Provider Gateway & /thinking".to_string(),
                    description: "Switch between Gemini Live, OpenRouter, OpenAI, Groq, or local Ollama with Ctrl+K and tune provider-aware reasoning depth with /thinking.".to_string(),
                },
                AppFeature {
                    title: "SQLite Sessions, Memory & Reminders".to_string(),
                    description: "Multi-chat SQLite WAL store (febre.db) with AI auto-titles, 1M chat context + 3M/24h quota tracking, long-term memory, and local reminders.".to_string(),
                },
                AppFeature {
                    title: "Native Windows Integration & Vision".to_string(),
                    description: "Single-instance taskbar integration, clipboard image paste, screen/camera vision capture, indexed Smart App Launcher, and guided onboarding modal.".to_string(),
                },
                AppFeature {
                    title: "Mods Catalog, Plugins & MCP OAuth".to_string(),
                    description: "Extend Febre via the Mods catalog, drop-in *.plugin.json tools, or Model Context Protocol servers over stdio and HTTP with OAuth support and log secret redaction.".to_string(),
                },
            ],
            docs: AppDocs {
                intro: Some("Febre v0.2.0 for Windows 10/11 (x64) includes native Windows integration, DPAPI secret vault, onboarding & mods modals, MCP OAuth, reminders, and /thinking reasoning controls. Type / in the composer for autocomplete.".to_string()),
                commands: vec![
                    AppCommandDoc { cmd: "/help".to_string(), desc: "Show all commands and shortcuts".to_string() },
                    AppCommandDoc { cmd: "/thinking".to_string(), desc: "Pick or set AI thinking level".to_string() },
                    AppCommandDoc { cmd: "/model".to_string(), desc: "Switch AI provider & model".to_string() },
                    AppCommandDoc { cmd: "/screen".to_string(), desc: "Capture screen and ask Febre".to_string() },
                    AppCommandDoc { cmd: "/clip".to_string(), desc: "Read current OS clipboard content (secrets redacted)".to_string() },
                ],
                shortcuts: vec![
                    "Ctrl+K / Ctrl+M — Open Model Gateway picker".to_string(),
                    "Ctrl+H — Open SQLite chat history".to_string(),
                    "Enter / Shift+Enter — Send message / insert newline".to_string(),
                    "Esc ×2 — Interrupt active response or speech".to_string(),
                ],
                data_paths: vec![
                    "%APPDATA%\\Febre\\febre.db — Sessions & daily quota (SQLite WAL)".to_string(),
                    "%APPDATA%\\Febre\\memory\\long_term.json — Persistent memory".to_string(),
                    "portable.flag — Store all data beside febre.exe".to_string(),
                ],
                build_cmd_windows: Some("cargo build --release\n.\\scripts\\build-desktop.ps1 -InstallShortcut".to_string()),
                build_cmd_macos: Some("cargo build --release\n./target/release/febre".to_string()),
                ..Default::default()
            },
            releases: Vec::new(),
            latest_release: None,
            created_at: String::new(),
            updated_at: String::new(),
        },
        AppEntry {
            slug: "cosmicfiles".to_string(),
            name: "CosmicFiles".to_string(),
            tagline: "Fast, focused, GPU-accelerated Windows file manager written in Rust & GPUI.".to_string(),
            description: "CosmicFiles is a clean Windows File Explorer replacement written in Rust & GPUI. It delivers DirectLook spacebar preview, ultra-fast NTFS MFT search, native Open/Save COM dialog hooks, a built-in archive engine, offline media conversion, and an official Inno Setup 6 Windows installer — with zero bloat and zero telemetry.".to_string(),
            category: "File Manager".to_string(),
            status: AppStatus::Available,
            icon: "/assets/cosmicfiles.png".to_string(),
            tech_stack: "Rust · GPUI".to_string(),
            platforms: vec![OsPlatform::Windows],
            github_repo: "StephanHunt/CosmicFiles".to_string(),
            featured: true,
            sort_order: 3,
            features: vec![
                AppFeature {
                    title: "DirectLook Instant Preview".to_string(),
                    description: "Press Spacebar to preview images, videos, audio, PDFs, code, and documents instantly via the dedicated directlook.exe viewer.".to_string(),
                },
                AppFeature {
                    title: "NTFS MFT Instant Search".to_string(),
                    description: "Blazing-fast native NTFS Master File Table search and live directory filtering without freezing the UI.".to_string(),
                },
                AppFeature {
                    title: "Deep Windows Shell Integration".to_string(),
                    description: "Default File Manager registration (Win+E, This PC, Recycle Bin), native Open/Save COM dialog hooks (cosmicfiles_dialog.dll), UAC elevation worker, and context menus.".to_string(),
                },
                AppFeature {
                    title: "GPU-Accelerated GPUI Visuals".to_string(),
                    description: "Smooth native GPUI rendering with Windows Mica, MicaAlt, Acrylic, and Solid materials, multi-tabs, dual-pane view, and custom theme.toml packs.".to_string(),
                },
                AppFeature {
                    title: "Built-in Archive Engine".to_string(),
                    description: "Browse inside and edit .zip, .7z, .rar, .tar, .gz, .zst, .xz, and .iso volumes seamlessly like normal folders.".to_string(),
                },
                AppFeature {
                    title: "Offline Utilities & Workflows".to_string(),
                    description: "Offline audio/video/image/document converter, Git status badges, SFTP/FTP remote browsing, Auto-Organizer, and Snipping Tool.".to_string(),
                },
            ],
            docs: AppDocs {
                intro: Some("CosmicFiles v2.0 is available for Windows 10/11 (x64). Keep all 5 binaries (CosmicFiles.exe, directlook.exe, cosmicfiles_dialog.dll, cosmicfiles-elevated.exe, cosmicfiles-launcher.exe) together or use the Inno Setup installer wizard.".to_string()),
                shortcuts: vec![
                    "Space — DirectLook instant file preview".to_string(),
                    "Ctrl+T — Open new folder tab".to_string(),
                    "Ctrl+Shift+S — Toggle dual split-pane view".to_string(),
                    "Ctrl+L — Focus path bar".to_string(),
                    "Ctrl+F — Instant NTFS MFT / folder search".to_string(),
                    "F2 — Rename selected item".to_string(),
                    "Alt+Enter — Inspect file properties".to_string(),
                ],
                build_cmd_windows: Some("git clone https://github.com/StephanHunt/CosmicFiles.git\ncd CosmicFiles\ncargo build --release -p rf-app -p rf-dialog -p rf-elevate -p rf-launcher".to_string()),
                ..Default::default()
            },
            releases: Vec::new(),
            latest_release: None,
            created_at: String::new(),
            updated_at: String::new(),
        },
        AppEntry {
            slug: "zentra".to_string(),
            name: "Zentra".to_string(),
            tagline: "A private, local-first desktop web browser built for speed, calm focus, and full local control.".to_string(),
            description: "Zentra is a private, local-first desktop web browser built with Electron 45, Chromium, React 19, TypeScript, and node:sqlite — featuring built-in tracker blocking (Privacy Shield), isolated private windows (Tor Travel), Orbital Lab web modules, Deep Archive favorites, and optional confirm-before-send AI.".to_string(),
            category: "Web Browser".to_string(),
            status: AppStatus::Available,
            icon: "https://raw.githubusercontent.com/StephanHunt/Zentra/main/resources/icons/zentra.png".to_string(),
            tech_stack: "Electron · React · SQLite".to_string(),
            platforms: vec![OsPlatform::Windows, OsPlatform::Linux],
            github_repo: "StephanHunt/Zentra".to_string(),
            featured: true,
            sort_order: 4,
            features: vec![
                AppFeature {
                    title: "Multi-Tab WebContentsView Engine".to_string(),
                    description: "Isolated Chromium tabs with smart address bar (DuckDuckGo, Google, Brave Search, Startpage), Find in Page, Page Zoom, safe popups, and native context menus.".to_string(),
                },
                AppFeature {
                    title: "Privacy Shield (Ad & Tracker Blocker)".to_string(),
                    description: "Offline baseline filter list (153 domain rules), optional Peter Lowe's List updates, global toggle, per-site allowlist, and live blocked-request counters.".to_string(),
                },
                AppFeature {
                    title: "Tor Travel (Private Windows)".to_string(),
                    description: "Isolated in-memory Electron sessions separated from normal cookies, cache, storage, history, and downloads; automatically wiped on close.".to_string(),
                },
                AppFeature {
                    title: "Orbital Lab & Deep Archive".to_string(),
                    description: "Built-in web modules (Orbital Dark Mode, Focus Reader Mode, Motion Calm, Custom CSS), unpacked extension loader in zentra://orbital-lab, and visual favorites in zentra://deep-archive.".to_string(),
                },
                AppFeature {
                    title: "Local-First SQLite Storage".to_string(),
                    description: "Bookmarks, history, downloads, allowlists, and settings stored locally in node:sqlite (schema v3) with VACUUM INTO backups and shortcut management.".to_string(),
                },
                AppFeature {
                    title: "Optional Confirm-Before-Send AI".to_string(),
                    description: "Opt-in OpenAI-Compatible & Google Gemini sidebar in the Main Process with OS-level safeStorage encryption and mandatory confirmation before sending any page text.".to_string(),
                },
            ],
            docs: AppDocs {
                intro: Some("Zentra v1.0 is available for Windows x64 (Inno Setup wizard and portable .zip) with zero cloud sync, zero accounts, and local SQLite storage in %APPDATA%\\Zentra.".to_string()),
                shortcuts: vec![
                    "Ctrl+T — New tab".to_string(),
                    "Ctrl+W — Close active tab".to_string(),
                    "Ctrl+Tab / Ctrl+Shift+Tab — Switch tabs".to_string(),
                    "Ctrl+L — Focus address bar".to_string(),
                    "Ctrl+F — Find in page".to_string(),
                    "Ctrl+= / Ctrl+- / Ctrl+0 — Zoom in / out / reset to 100%".to_string(),
                    "Ctrl+R / F5 — Reload current page".to_string(),
                    "Alt+Left / Alt+Right — Go back / forward".to_string(),
                    "Ctrl+Shift+N — Open Private Window (Tor Travel)".to_string(),
                ],
                data_paths: vec![
                    "%APPDATA%\\Zentra\\ — Profile data, zentra.db, cached filters (Windows)".to_string(),
                    "~/.config/Zentra/ — Profile data, zentra.db, cached filters (Linux)".to_string(),
                ],
                build_cmd_windows: Some("git clone https://github.com/StephanHunt/Zentra.git\ncd Zentra\nnpm ci\nnpm run make".to_string()),
                ..Default::default()
            },
            releases: Vec::new(),
            latest_release: None,
            created_at: String::new(),
            updated_at: String::new(),
        },
    ]
}
