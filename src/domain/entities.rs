use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::domain::enums::{AppStatus, OsPlatform, ReleaseSource};

pub const DEFAULT_HUB_BASE_URL: &str = "https://cosmiclauncher.febrix.workers.dev";
pub const DEFAULT_AUTO_CHECK_MINUTES: u64 = 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HubCatalogResponse {
    pub apps: Vec<AppEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppFeature {
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppCommandDoc {
    pub cmd: String,
    pub desc: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppDocs {
    pub intro: Option<String>,
    #[serde(default)]
    pub commands: Vec<AppCommandDoc>,
    #[serde(default)]
    pub shortcuts: Vec<String>,
    #[serde(default, rename = "dataPaths")]
    pub data_paths: Vec<String>,
    pub architecture: Option<String>,
    #[serde(rename = "buildCmdWindows")]
    pub build_cmd_windows: Option<String>,
    #[serde(rename = "buildCmdMacos")]
    pub build_cmd_macos: Option<String>,
    #[serde(rename = "verifyCmdWindows")]
    pub verify_cmd_windows: Option<String>,
    #[serde(rename = "verifyCmdMacos")]
    pub verify_cmd_macos: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseArtifact {
    pub id: String,
    pub filename: String,
    pub platform: OsPlatform,
    pub url: String,
    #[serde(rename = "sizeLabel")]
    pub size_label: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub recommended: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseEntry {
    pub id: String,
    pub app_slug: String,
    pub tag: String,
    pub version: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub published_at: String,
    #[serde(default)]
    pub is_latest: bool,
    #[serde(default = "default_source")]
    pub source: ReleaseSource,
    #[serde(default)]
    pub artifacts: Vec<ReleaseArtifact>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

fn default_source() -> ReleaseSource {
    ReleaseSource::Manual
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub slug: String,
    pub name: String,
    pub tagline: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: String,
    pub status: AppStatus,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub tech_stack: String,
    #[serde(default)]
    pub platforms: Vec<OsPlatform>,
    #[serde(default)]
    pub github_repo: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub features: Vec<AppFeature>,
    #[serde(default)]
    pub docs: AppDocs,
    #[serde(default)]
    pub releases: Vec<ReleaseEntry>,
    #[serde(default, rename = "latestRelease")]
    pub latest_release: Option<ReleaseEntry>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub slug: String,
    pub version: String,
    pub tag: String,
    pub channel: String,
    pub install_dir: PathBuf,
    pub executable_path: PathBuf,
    pub installed_sha256: String,
    pub previous_tag: Option<String>,
    pub auto_update: bool,
    pub installed_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CurrentPointer {
    pub slug: String,
    pub active_tag: String,
    pub previous_tag: Option<String>,
    pub executable_rel_path: String,
    pub sha256: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallHistoryEntry {
    pub id: i64,
    pub slug: String,
    pub action: String,
    pub from_tag: Option<String>,
    pub to_tag: Option<String>,
    pub status: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherSettings {
    pub hub_base_url: String,
    pub auto_check_minutes: u64,
    pub github_fallback: bool,
    pub prelaunch_verify: bool,
    pub create_shortcuts: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            hub_base_url: DEFAULT_HUB_BASE_URL.to_string(),
            auto_check_minutes: DEFAULT_AUTO_CHECK_MINUTES,
            github_fallback: true,
            prelaunch_verify: false,
            create_shortcuts: false,
        }
    }
}
