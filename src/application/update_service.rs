use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;
use semver::Version;

use crate::domain::entities::{
    AppEntry, CurrentPointer, InstalledApp, ReleaseArtifact, ReleaseEntry,
};
use crate::domain::enums::{OsPlatform, ReleaseChannel};
use crate::domain::errors::LauncherError;
use crate::domain::ports::StorePort;
use crate::infrastructure::os_platform::discover_executable;
use crate::infrastructure::paths::LauncherPaths;

pub fn parse_semver_tag(tag: &str) -> Option<Version> {
    Version::parse(tag.trim().trim_start_matches(['v', 'V'])).ok()
}

pub fn is_newer_version(installed_tag: &str, candidate_tag: &str, channel: ReleaseChannel) -> bool {
    let installed_ver = parse_semver_tag(installed_tag);
    let candidate_ver = parse_semver_tag(candidate_tag);

    match (installed_ver, candidate_ver) {
        (Some(inst), Some(cand)) => {
            if channel == ReleaseChannel::Stable && !cand.pre.is_empty() && inst.pre.is_empty() {
                return false;
            }
            cand > inst
        }
        _ => candidate_tag.trim() != installed_tag.trim(),
    }
}

pub fn filter_library_apps(catalog: &[AppEntry]) -> Vec<&AppEntry> {
    catalog
        .iter()
        .filter(|app| app.slug != "cosmiclauncher")
        .collect()
}

pub fn pick_latest_release_for_channel(
    app: &AppEntry,
    channel: ReleaseChannel,
) -> Option<&ReleaseEntry> {
    let matching: Vec<&ReleaseEntry> = app
        .releases
        .iter()
        .filter(|rel| match channel {
            ReleaseChannel::Stable => parse_semver_tag(&rel.tag)
                .map(|v| v.pre.is_empty())
                .unwrap_or(true),
            ReleaseChannel::Beta => true,
        })
        .collect();

    if matching.is_empty() {
        return app.latest_release.as_ref();
    }

    if let Some(best) = matching.iter().copied().max_by(|a, b| {
        match (parse_semver_tag(&a.tag), parse_semver_tag(&b.tag)) {
            (Some(va), Some(vb)) => va.cmp(&vb),
            _ => a.published_at.cmp(&b.published_at),
        }
    }) {
        return Some(best);
    }

    matching
        .iter()
        .copied()
        .find(|r| r.is_latest)
        .or_else(|| matching.first().copied())
}

/// Deterministic artifact selection following Section 4.2 rules.
pub fn select_artifact_for_platform<'a>(
    artifacts: &'a [ReleaseArtifact],
    os: OsPlatform,
    arch: &str,
) -> Option<&'a ReleaseArtifact> {
    let is_ignored_file = |filename: &str| -> bool {
        let lower = filename.to_ascii_lowercase();
        lower.contains("sha256sum")
            || lower.ends_with(".txt")
            || lower.ends_with(".sha256")
            || lower.ends_with(".sig")
            || lower.ends_with(".asc")
            || lower.ends_with(".json")
    };

    let candidates: Vec<&ReleaseArtifact> = artifacts
        .iter()
        .filter(|a| a.platform == os || a.platform == OsPlatform::Universal)
        .filter(|a| !is_ignored_file(&a.filename))
        .collect();

    if candidates.is_empty() {
        return None;
    }

    let arch_score = |filename: &str| -> u8 {
        if os != OsPlatform::Macos {
            return 1;
        }
        let lower = filename.to_ascii_lowercase();
        let is_universal = lower.contains("universal");
        if arch == "aarch64" || arch == "arm64" {
            if lower.contains("arm64") || lower.contains("aarch64") {
                3
            } else if is_universal {
                2
            } else {
                0
            }
        } else if lower.contains("x86_64") || lower.contains("amd64") || lower.contains("intel") {
            3
        } else if is_universal {
            2
        } else {
            0
        }
    };

    let is_non_installer = |filename: &str| -> u8 {
        let lower = filename.to_ascii_lowercase();
        if lower.contains("setup") || lower.contains("installer") {
            0
        } else {
            1
        }
    };

    let format_score = |filename: &str| -> u8 {
        let lower = filename.to_ascii_lowercase();
        if lower.ends_with(".zip")
            || lower.ends_with(".tar.gz")
            || lower.ends_with(".tgz")
            || lower.ends_with(".dmg")
        {
            2
        } else if lower.ends_with(".exe") {
            1
        } else {
            0
        }
    };

    candidates.into_iter().max_by_key(|a| {
        (
            arch_score(&a.filename),
            is_non_installer(&a.filename),
            format_score(&a.filename),
            u8::from(a.recommended),
        )
    })
}

pub fn write_current_pointer_atomic(
    app_dir: &Path,
    pointer: &CurrentPointer,
) -> Result<(), LauncherError> {
    fs::create_dir_all(app_dir)?;
    let tmp_path = app_dir.join("current.json.tmp");
    let final_path = app_dir.join("current.json");

    let json = serde_json::to_string_pretty(pointer)
        .map_err(|e| LauncherError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;

    {
        let mut file = File::create(&tmp_path)?;
        file.write_all(json.as_bytes())?;
        let _ = file.sync_all();
    }

    if let Err(err) = fs::rename(&tmp_path, &final_path) {
        // On Windows, renaming over an existing file can fail depending on FS semantics.
        if final_path.exists() {
            fs::remove_file(&final_path)?;
            fs::rename(&tmp_path, &final_path)?;
        } else {
            return Err(err.into());
        }
    }

    Ok(())
}

pub fn read_current_pointer(app_dir: &Path) -> Result<Option<CurrentPointer>, LauncherError> {
    let path = app_dir.join("current.json");
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)?;
    let ptr: CurrentPointer = serde_json::from_str(&raw)
        .map_err(|e| LauncherError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    Ok(Some(ptr))
}

pub fn list_local_versions(paths: &LauncherPaths, slug: &str) -> Vec<String> {
    let dir = paths.app_versions_dir(slug);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut versions: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    versions.sort_by(|a, b| match (parse_semver_tag(b), parse_semver_tag(a)) {
        (Some(vb), Some(va)) => vb.cmp(&va),
        _ => b.cmp(a),
    });
    versions
}

pub fn compute_relative_path(base: &Path, full: &Path) -> PathBuf {
    full.strip_prefix(base)
        .map(Path::to_path_buf)
        .unwrap_or_else(|_| full.file_name().map(PathBuf::from).unwrap_or_default())
}

pub fn rollback_app(
    paths: &LauncherPaths,
    store: &dyn StorePort,
    slug: &str,
    target_tag: &str,
) -> Result<InstalledApp, LauncherError> {
    let version_dir = paths.app_version_dir(slug, target_tag);
    if !version_dir.is_dir() {
        return Err(LauncherError::ExecutableNotFound(format!(
            "Local version {target_tag} not found for {slug}"
        )));
    }

    let exe_path = discover_executable(&version_dir, slug)?;
    let existing = store.get_installed(slug)?;
    let old_tag = existing.as_ref().map(|e| e.tag.clone());
    let now = Utc::now().to_rfc3339();
    let app_dir = paths.app_dir(slug);

    let pointer = CurrentPointer {
        slug: slug.to_string(),
        active_tag: target_tag.to_string(),
        previous_tag: old_tag.clone().filter(|t| t != target_tag),
        executable_rel_path: compute_relative_path(&version_dir, &exe_path)
            .to_string_lossy()
            .to_string(),
        sha256: String::new(),
        updated_at: now.clone(),
    };
    write_current_pointer_atomic(&app_dir, &pointer)?;

    let updated = InstalledApp {
        slug: slug.to_string(),
        version: target_tag.trim_start_matches(['v', 'V']).to_string(),
        tag: target_tag.to_string(),
        channel: existing
            .as_ref()
            .map(|e| e.channel.clone())
            .unwrap_or_else(|| "stable".to_string()),
        install_dir: version_dir,
        executable_path: exe_path,
        installed_sha256: String::new(),
        previous_tag: old_tag.clone().filter(|t| t != target_tag),
        auto_update: existing.as_ref().map(|e| e.auto_update).unwrap_or(true),
        installed_at: existing
            .as_ref()
            .map(|e| e.installed_at.clone())
            .unwrap_or_else(|| now.clone()),
        updated_at: now,
    };

    store.upsert_installed(&updated)?;
    let _ = store.append_history(
        slug,
        "rollback",
        old_tag.as_deref(),
        Some(target_tag),
        "ok",
        &format!("Rolled back to {target_tag}"),
    );
    Ok(updated)
}
