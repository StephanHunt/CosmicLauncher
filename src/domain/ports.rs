use std::path::Path;

use async_trait::async_trait;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::domain::entities::{AppEntry, InstallHistoryEntry, InstalledApp};
use crate::domain::errors::LauncherError;

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub bytes_per_sec: f64,
}

#[derive(Debug, Clone)]
pub struct CatalogFetchResult {
    pub apps: Vec<AppEntry>,
    pub etag: Option<String>,
    pub from_cache: bool,
}

#[async_trait]
pub trait CatalogPort: Send + Sync {
    async fn fetch_catalog(
        &self,
        cached_etag: Option<&str>,
    ) -> Result<CatalogFetchResult, LauncherError>;
}

#[async_trait]
pub trait DownloadPort: Send + Sync {
    async fn download_to_file(
        &self,
        url: &str,
        dest_part: &Path,
        cancel: CancellationToken,
        progress_tx: mpsc::Sender<DownloadProgress>,
    ) -> Result<String, LauncherError>;
}

pub trait VerifierPort: Send + Sync {
    fn validate_download_url(&self, raw_url: &str) -> Result<(), LauncherError>;
    fn compute_file_sha256(&self, path: &Path) -> Result<String, LauncherError>;
    fn verify_sha256(
        &self,
        filename: &str,
        expected: &str,
        actual: &str,
    ) -> Result<(), LauncherError>;
}

pub trait ArchivePort: Send + Sync {
    /// Safely extracts .zip or .tar.gz into `dest_dir` with Zip Slip protection.
    /// Rejects absolute paths, `..` segments, and symlinks escaping `dest_dir`.
    fn extract_safe(&self, archive_path: &Path, dest_dir: &Path) -> Result<(), LauncherError>;
}

pub trait StorePort: Send + Sync {
    fn list_installed(&self) -> Result<Vec<InstalledApp>, LauncherError>;
    fn get_installed(&self, slug: &str) -> Result<Option<InstalledApp>, LauncherError>;
    fn upsert_installed(&self, app: &InstalledApp) -> Result<(), LauncherError>;
    fn remove_installed(&self, slug: &str) -> Result<(), LauncherError>;
    fn append_history(
        &self,
        slug: &str,
        action: &str,
        from_tag: Option<&str>,
        to_tag: Option<&str>,
        status: &str,
        detail: &str,
    ) -> Result<(), LauncherError>;
    fn list_history(
        &self,
        slug: Option<&str>,
        limit: usize,
    ) -> Result<Vec<InstallHistoryEntry>, LauncherError>;
    fn get_setting(&self, key: &str) -> Result<Option<String>, LauncherError>;
    fn set_setting(&self, key: &str, value: &str) -> Result<(), LauncherError>;
}

pub trait ProcessPort: Send + Sync {
    fn launch_detached(&self, exe_path: &Path, work_dir: &Path) -> Result<u32, LauncherError>;
    fn is_pid_running(&self, pid: u32) -> bool;
    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), LauncherError>;
    fn create_shortcut(&self, app_name: &str, target_exe: &Path) -> Result<(), LauncherError>;
}
