use std::fs;
use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::application::events::AppEvent;
use crate::application::self_update;
use crate::application::update_service::{
    compute_relative_path, select_artifact_for_platform, write_current_pointer_atomic,
};
use crate::domain::entities::{AppEntry, CurrentPointer, InstalledApp};
use crate::domain::enums::{LogLevel, TaskPhase};
use crate::domain::errors::LauncherError;
use crate::domain::ports::{
    ArchivePort, DownloadPort, DownloadProgress, ProcessPort, StorePort, VerifierPort,
};
use crate::infrastructure::os_platform::{current_arch, current_os_platform, discover_executable};
use crate::infrastructure::paths::{sanitize_segment, LauncherPaths};

pub struct InstallService {
    paths: LauncherPaths,
    store: Arc<dyn StorePort>,
    downloader: Arc<dyn DownloadPort>,
    verifier: Arc<dyn VerifierPort>,
    archive: Arc<dyn ArchivePort>,
    process: Arc<dyn ProcessPort>,
}

impl InstallService {
    pub fn new(
        paths: LauncherPaths,
        store: Arc<dyn StorePort>,
        downloader: Arc<dyn DownloadPort>,
        verifier: Arc<dyn VerifierPort>,
        archive: Arc<dyn ArchivePort>,
        process: Arc<dyn ProcessPort>,
    ) -> Self {
        Self {
            paths,
            store,
            downloader,
            verifier,
            archive,
            process,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn install_or_update(
        &self,
        app: &AppEntry,
        tag: &str,
        allow_missing_digest: bool,
        create_shortcuts: bool,
        cancel: CancellationToken,
        emit: impl Fn(AppEvent) + Send + Sync + 'static,
    ) -> Result<Option<InstalledApp>, LauncherError> {
        let release = app
            .releases
            .iter()
            .find(|r| r.tag == tag)
            .or_else(|| app.latest_release.as_ref().filter(|r| r.tag == tag))
            .ok_or_else(|| {
                LauncherError::Network(format!("Release {tag} not found for {}", app.name))
            })?;

        let artifact =
            select_artifact_for_platform(&release.artifacts, current_os_platform(), current_arch())
                .ok_or_else(|| {
                    LauncherError::Os(format!(
                        "No compatible artifact found for {} ({tag}) on this OS",
                        app.name
                    ))
                })?;

        self.verifier.validate_download_url(&artifact.url)?;

        if artifact.sha256.trim().is_empty() && !allow_missing_digest {
            emit(AppEvent::NeedsUnsignedConfirm {
                slug: app.slug.clone(),
                tag: release.tag.clone(),
                filename: artifact.filename.clone(),
            });
            return Ok(None);
        }

        let staging_dir = self.paths.staging_dir();
        fs::create_dir_all(&staging_dir)?;
        let ext_suffix = archive_suffix(&artifact.filename);
        let part_path = staging_dir.join(format!(
            "{}-{}{}.part",
            sanitize_segment(&app.slug),
            sanitize_segment(&release.tag),
            ext_suffix
        ));

        emit(AppEvent::ConsoleLog {
            level: LogLevel::Info,
            msg: format!(
                "Downloading {} ({})...",
                artifact.filename, artifact.size_label
            ),
        });

        let (prog_tx, mut prog_rx) = mpsc::channel::<DownloadProgress>(32);
        let emit_arc = Arc::new(emit);
        let emit_prog = Arc::clone(&emit_arc);
        let slug_prog = app.slug.clone();
        let tag_prog = release.tag.clone();

        let forward_task = tokio::spawn(async move {
            while let Some(p) = prog_rx.recv().await {
                emit_prog(AppEvent::DownloadProgress {
                    slug: slug_prog.clone(),
                    tag: tag_prog.clone(),
                    phase: TaskPhase::Downloading,
                    downloaded: p.downloaded_bytes,
                    total: p.total_bytes,
                    bytes_per_sec: p.bytes_per_sec,
                });
            }
        });

        let actual_sha = match self
            .downloader
            .download_to_file(&artifact.url, &part_path, cancel, prog_tx)
            .await
        {
            Ok(hash) => {
                let _ = forward_task.await;
                hash
            }
            Err(err) => {
                let _ = forward_task.await;
                let _ = fs::remove_file(&part_path);
                let _ = self.store.append_history(
                    &app.slug,
                    "install",
                    None,
                    Some(&release.tag),
                    "failed",
                    &err.to_string(),
                );
                return Err(err);
            }
        };

        emit_arc(AppEvent::DownloadProgress {
            slug: app.slug.clone(),
            tag: release.tag.clone(),
            phase: TaskPhase::Verifying,
            downloaded: 0,
            total: None,
            bytes_per_sec: 0.0,
        });

        if !artifact.sha256.trim().is_empty() {
            if let Err(err) =
                self.verifier
                    .verify_sha256(&artifact.filename, &artifact.sha256, &actual_sha)
            {
                let _ = fs::remove_file(&part_path);
                emit_arc(AppEvent::VerifyResult {
                    slug: app.slug.clone(),
                    ok: false,
                    filename: artifact.filename.clone(),
                    expected: artifact.sha256.trim().to_ascii_lowercase(),
                    actual: actual_sha.clone(),
                });
                let _ = self.store.append_history(
                    &app.slug,
                    "verify",
                    None,
                    Some(&release.tag),
                    "failed",
                    &err.to_string(),
                );
                return Err(err);
            }

            emit_arc(AppEvent::ConsoleLog {
                level: LogLevel::Ok,
                msg: format!(
                    "SHA-256 verified for {} ({}…)",
                    artifact.filename,
                    &actual_sha[..actual_sha.len().min(12)]
                ),
            });
        } else {
            emit_arc(AppEvent::ConsoleLog {
                level: LogLevel::Warn,
                msg: format!(
                    "Proceeding with user-approved unsigned artifact {}",
                    artifact.filename
                ),
            });
        }

        emit_arc(AppEvent::DownloadProgress {
            slug: app.slug.clone(),
            tag: release.tag.clone(),
            phase: TaskPhase::Extracting,
            downloaded: 0,
            total: None,
            bytes_per_sec: 0.0,
        });

        let version_dir = self.paths.app_version_dir(&app.slug, &release.tag);
        if version_dir.exists() {
            let _ = fs::remove_dir_all(&version_dir);
        }
        fs::create_dir_all(&version_dir)?;

        let lower_name = artifact.filename.to_ascii_lowercase();
        if lower_name.ends_with(".zip")
            || lower_name.ends_with(".tar.gz")
            || lower_name.ends_with(".tgz")
        {
            let archive_work = staging_dir.join(format!(
                "{}-{}{}",
                sanitize_segment(&app.slug),
                sanitize_segment(&release.tag),
                ext_suffix
            ));
            let _ = fs::remove_file(&archive_work);
            fs::rename(&part_path, &archive_work)?;

            let archive = Arc::clone(&self.archive);
            let extract_dest = version_dir.clone();
            let extract_src = archive_work.clone();
            let res = tokio::task::spawn_blocking(move || {
                archive.extract_safe(&extract_src, &extract_dest)
            })
            .await
            .map_err(|e| LauncherError::Archive(format!("Extraction task failed: {e}")))?;

            let _ = fs::remove_file(&archive_work);
            if let Err(err) = res {
                let _ = fs::remove_dir_all(&version_dir);
                return Err(err);
            }
        } else {
            let dest_file = version_dir.join(&artifact.filename);
            fs::rename(&part_path, &dest_file)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dest_file, fs::Permissions::from_mode(0o755));
            }
        }

        let exe_path = discover_executable(&version_dir, &app.slug)?;

        if app.slug == "cosmiclauncher" {
            self_update::apply_self_update(&exe_path)?;
            emit_arc(AppEvent::ConsoleLog {
                level: LogLevel::Ok,
                msg: format!(
                    "CosmicLauncher {} staged — restarting to finish update.",
                    release.tag
                ),
            });
            emit_arc(AppEvent::SelfUpdateReadyToRestart);
            return Ok(None);
        }

        emit_arc(AppEvent::DownloadProgress {
            slug: app.slug.clone(),
            tag: release.tag.clone(),
            phase: TaskPhase::Switching,
            downloaded: 0,
            total: None,
            bytes_per_sec: 0.0,
        });

        let existing = self.store.get_installed(&app.slug)?;
        let old_tag = existing.as_ref().map(|e| e.tag.clone());
        let previous_tag = old_tag
            .clone()
            .filter(|t| t != &release.tag)
            .or_else(|| existing.as_ref().and_then(|e| e.previous_tag.clone()));
        let now = Utc::now().to_rfc3339();

        let exe_sha = if exe_path.is_file() {
            self.verifier
                .compute_file_sha256(&exe_path)
                .unwrap_or_else(|_| actual_sha.clone())
        } else {
            actual_sha.clone()
        };

        let pointer = CurrentPointer {
            slug: app.slug.clone(),
            active_tag: release.tag.clone(),
            previous_tag: previous_tag.clone(),
            executable_rel_path: compute_relative_path(&version_dir, &exe_path)
                .to_string_lossy()
                .to_string(),
            sha256: exe_sha.clone(),
            updated_at: now.clone(),
        };
        write_current_pointer_atomic(&self.paths.app_dir(&app.slug), &pointer)?;

        let installed = InstalledApp {
            slug: app.slug.clone(),
            version: release.version.clone(),
            tag: release.tag.clone(),
            channel: existing
                .as_ref()
                .map(|e| e.channel.clone())
                .unwrap_or_else(|| "stable".to_string()),
            install_dir: version_dir,
            executable_path: exe_path.clone(),
            installed_sha256: exe_sha,
            previous_tag,
            auto_update: existing.as_ref().map(|e| e.auto_update).unwrap_or(true),
            installed_at: existing
                .as_ref()
                .map(|e| e.installed_at.clone())
                .unwrap_or_else(|| now.clone()),
            updated_at: now,
        };

        self.store.upsert_installed(&installed)?;
        let action = if old_tag.is_some() {
            "update"
        } else {
            "install"
        };
        let _ = self.store.append_history(
            &app.slug,
            action,
            old_tag.as_deref(),
            Some(&release.tag),
            "ok",
            &format!("Installed {} ({})", artifact.filename, release.tag),
        );

        if create_shortcuts {
            if let Err(err) = self.process.create_shortcut(&app.name, &exe_path) {
                emit_arc(AppEvent::ConsoleLog {
                    level: LogLevel::Warn,
                    msg: format!("Shortcut creation skipped: {err}"),
                });
            }
        }

        emit_arc(AppEvent::ConsoleLog {
            level: LogLevel::Ok,
            msg: format!("Installed {} {} successfully.", app.name, release.tag),
        });

        Ok(Some(installed))
    }

    pub fn verify_installed(
        &self,
        slug: &str,
    ) -> Result<(bool, String, String, String), LauncherError> {
        let installed = self
            .store
            .get_installed(slug)?
            .ok_or_else(|| LauncherError::ExecutableNotFound(format!("{slug} is not installed")))?;

        let target: &Path = &installed.executable_path;
        let filename = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(slug)
            .to_string();

        if !target.is_file() {
            return Err(LauncherError::ExecutableNotFound(
                target.to_string_lossy().to_string(),
            ));
        }

        let actual = self.verifier.compute_file_sha256(target)?;
        let expected = installed.installed_sha256.trim().to_ascii_lowercase();
        let ok = expected.is_empty() || expected == actual;

        let _ = self.store.append_history(
            slug,
            "verify",
            Some(&installed.tag),
            Some(&installed.tag),
            if ok { "ok" } else { "failed" },
            &format!("SHA-256 {}", if ok { "matched" } else { "mismatch" }),
        );

        Ok((ok, filename, expected, actual))
    }

    pub fn uninstall(&self, slug: &str) -> Result<(), LauncherError> {
        let app_dir = self.paths.app_dir(slug);
        if app_dir.exists() {
            fs::remove_dir_all(&app_dir)?;
        }
        let existing = self.store.get_installed(slug)?;
        self.store.remove_installed(slug)?;
        let _ = self.store.append_history(
            slug,
            "uninstall",
            existing.as_ref().map(|e| e.tag.as_str()),
            None,
            "ok",
            "Removed managed application directory",
        );
        Ok(())
    }
}

fn archive_suffix(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".tar.gz") {
        ".tar.gz"
    } else if lower.ends_with(".tgz") {
        ".tgz"
    } else if lower.ends_with(".zip") {
        ".zip"
    } else if lower.ends_with(".exe") {
        ".exe"
    } else {
        ""
    }
}
