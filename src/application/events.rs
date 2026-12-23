use std::path::PathBuf;

use crate::domain::entities::{AppEntry, InstalledApp, LauncherSettings};
use crate::domain::enums::{LogLevel, ReleaseChannel, TaskPhase};

#[derive(Debug, Clone)]
pub enum AppCommand {
    LoadInitialState,
    SyncCatalog {
        force_github_fallback: bool,
    },
    InstallOrUpdate {
        slug: String,
        tag: String,
        allow_missing_digest: bool,
    },
    CancelDownload {
        slug: String,
    },
    VerifyInstalled {
        slug: String,
    },
    Rollback {
        slug: String,
        target_tag: String,
    },
    Launch {
        slug: String,
    },
    Uninstall {
        slug: String,
    },
    UpdateAll,
    UpdateAppConfig {
        slug: String,
        channel: ReleaseChannel,
        auto_update: bool,
    },
    LoadLocalVersions {
        slug: String,
    },
    SaveSetting {
        key: String,
        value: String,
    },
    TogglePortable {
        enable: bool,
    },
    OpenFolder {
        slug: String,
    },
    OpenUrl {
        url: String,
    },
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    CatalogUpdated {
        apps: Vec<AppEntry>,
        from_cache: bool,
        offline: bool,
    },
    InstalledUpdated {
        installed: Vec<InstalledApp>,
    },
    SettingsLoaded(LauncherSettings),
    LocalVersionsLoaded {
        slug: String,
        versions: Vec<String>,
    },
    DiskFreeUpdated(Option<u64>),
    IconCached {
        slug: String,
        path: PathBuf,
    },
    DownloadProgress {
        slug: String,
        tag: String,
        phase: TaskPhase,
        downloaded: u64,
        total: Option<u64>,
        bytes_per_sec: f64,
    },
    DownloadFinished {
        slug: String,
        tag: String,
        ok: bool,
    },
    NeedsUnsignedConfirm {
        slug: String,
        tag: String,
        filename: String,
    },
    VerifyResult {
        slug: String,
        ok: bool,
        filename: String,
        expected: String,
        actual: String,
    },
    ProcessStateChanged {
        slug: String,
        pid: Option<u32>,
    },
    SelfUpdateReadyToRestart,
    ConsoleLog {
        level: LogLevel,
        msg: String,
    },
}

#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub msg: String,
}
