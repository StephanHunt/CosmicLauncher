use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::{Archive, EntryType};
use zip::ZipArchive;

use crate::domain::errors::LauncherError;
use crate::domain::ports::ArchivePort;

#[derive(Debug, Default, Clone, Copy)]
pub struct SafeArchiveExtractor;

impl SafeArchiveExtractor {
    fn validate_relative_path(raw: &str) -> Result<PathBuf, LauncherError> {
        if raw.is_empty() || raw.contains('\0') {
            return Err(LauncherError::Archive(format!(
                "Invalid archive entry path: {raw}"
            )));
        }

        let normalized = raw.replace('\\', "/");
        if normalized.starts_with('/') {
            return Err(LauncherError::Archive(format!(
                "Absolute path rejected in archive: {raw}"
            )));
        }

        // Reject Windows drive prefix like "C:" even on non-Windows hosts.
        let bytes = normalized.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Err(LauncherError::Archive(format!(
                "Drive-prefixed path rejected in archive: {raw}"
            )));
        }

        let mut clean = PathBuf::new();
        for comp in Path::new(&normalized).components() {
            match comp {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(LauncherError::Archive(format!(
                        "Path traversal rejected in archive: {raw}"
                    )));
                }
            }
        }

        if clean.as_os_str().is_empty() {
            return Err(LauncherError::Archive(format!(
                "Empty normalized path rejected in archive: {raw}"
            )));
        }

        Ok(clean)
    }

    fn ensure_inside(canonical_dest: &Path, target: &Path) -> Result<(), LauncherError> {
        let check_dir = if target.is_dir() {
            target
        } else {
            target.parent().ok_or_else(|| {
                LauncherError::Archive("Entry has no parent directory".to_string())
            })?
        };
        let canonical_parent = check_dir.canonicalize().map_err(|e| {
            LauncherError::Archive(format!("Failed to resolve destination path: {e}"))
        })?;
        if !canonical_parent.starts_with(canonical_dest) {
            return Err(LauncherError::Archive(
                "Archive entry escapes destination directory".to_string(),
            ));
        }
        Ok(())
    }

    fn is_symlink_target_safe(
        canonical_dest: &Path,
        link_parent: &Path,
        link_target: &Path,
    ) -> bool {
        if link_target.is_absolute() {
            return false;
        }
        let mut depth: i32 = 0;
        let Ok(rel_parent) = link_parent.strip_prefix(canonical_dest) else {
            return false;
        };
        for comp in rel_parent.components() {
            if matches!(comp, Component::Normal(_)) {
                depth += 1;
            }
        }
        for comp in link_target.components() {
            match comp {
                Component::Normal(_) => depth += 1,
                Component::CurDir => {}
                Component::ParentDir => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                Component::RootDir | Component::Prefix(_) => return false,
            }
        }
        true
    }

    fn extract_zip(archive_path: &Path, dest_dir: &Path) -> Result<(), LauncherError> {
        fs::create_dir_all(dest_dir)?;
        let canonical_dest = dest_dir.canonicalize()?;

        let file = File::open(archive_path)?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| LauncherError::Archive(format!("Invalid zip archive: {e}")))?;

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| LauncherError::Archive(format!("Zip entry error: {e}")))?;

            let raw_name = entry.name().to_string();
            // Skip pure root directory marker "." or "./"
            let trimmed = raw_name.trim_end_matches(['/', '\\']);
            if trimmed.is_empty() || trimmed == "." {
                continue;
            }

            let rel_path = Self::validate_relative_path(&raw_name)?;
            if entry.enclosed_name().is_none() {
                return Err(LauncherError::Archive(format!(
                    "Zip Slip entry rejected: {raw_name}"
                )));
            }

            if let Some(mode) = entry.unix_mode() {
                if (mode & 0o170000) == 0o120000 {
                    return Err(LauncherError::Archive(format!(
                        "Symlink entry rejected in zip archive: {raw_name}"
                    )));
                }
            }

            let out_path = canonical_dest.join(rel_path);

            if entry.is_dir() {
                fs::create_dir_all(&out_path)?;
                Self::ensure_inside(&canonical_dest, &out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                Self::ensure_inside(&canonical_dest, &out_path)?;
                let mut out_file = File::create(&out_path)?;
                io::copy(&mut entry, &mut out_file)?;

                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mode = entry.unix_mode().unwrap_or(0o644) & 0o777;
                    let perms = fs::Permissions::from_mode(if mode == 0 { 0o644 } else { mode });
                    let _ = fs::set_permissions(&out_path, perms);
                }
            }
        }

        Ok(())
    }

    fn extract_tar_gz(archive_path: &Path, dest_dir: &Path) -> Result<(), LauncherError> {
        fs::create_dir_all(dest_dir)?;
        let canonical_dest = dest_dir.canonicalize()?;

        let file = File::open(archive_path)?;
        let decoder = GzDecoder::new(file);
        let mut archive = Archive::new(decoder);

        let entries = archive
            .entries()
            .map_err(|e| LauncherError::Archive(format!("Invalid tar.gz archive: {e}")))?;

        for entry_res in entries {
            let mut entry =
                entry_res.map_err(|e| LauncherError::Archive(format!("Tar entry error: {e}")))?;
            let entry_path = entry
                .path()
                .map_err(|e| LauncherError::Archive(format!("Invalid tar path: {e}")))?
                .to_string_lossy()
                .to_string();

            let trimmed = entry_path.trim_end_matches(['/', '\\']);
            if trimmed.is_empty() || trimmed == "." {
                continue;
            }

            let rel_path = Self::validate_relative_path(&entry_path)?;
            let out_path = canonical_dest.join(rel_path);
            let entry_type = entry.header().entry_type();

            match entry_type {
                EntryType::Directory => {
                    fs::create_dir_all(&out_path)?;
                    Self::ensure_inside(&canonical_dest, &out_path)?;
                }
                EntryType::Regular => {
                    if let Some(parent) = out_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    Self::ensure_inside(&canonical_dest, &out_path)?;
                    let mut out_file = File::create(&out_path)?;
                    io::copy(&mut entry, &mut out_file)?;

                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        if let Ok(mode) = entry.header().mode() {
                            let perms = fs::Permissions::from_mode(mode & 0o777);
                            let _ = fs::set_permissions(&out_path, perms);
                        }
                    }
                }
                EntryType::Symlink => {
                    let link_target = entry
                        .link_name()
                        .map_err(|e| LauncherError::Archive(format!("Invalid symlink: {e}")))?
                        .ok_or_else(|| {
                            LauncherError::Archive("Missing symlink target".to_string())
                        })?;
                    let parent = out_path.parent().ok_or_else(|| {
                        LauncherError::Archive("Symlink has no parent directory".to_string())
                    })?;
                    fs::create_dir_all(parent)?;
                    if !Self::is_symlink_target_safe(&canonical_dest, parent, &link_target) {
                        return Err(LauncherError::Archive(format!(
                            "Escaping symlink rejected: {entry_path}"
                        )));
                    }
                    #[cfg(unix)]
                    {
                        let _ = std::os::unix::fs::symlink(&link_target, &out_path);
                    }
                }
                EntryType::Link => {
                    return Err(LauncherError::Archive(format!(
                        "Hardlink entry rejected in archive: {entry_path}"
                    )));
                }
                _ => {}
            }
        }

        Ok(())
    }
}

impl ArchivePort for SafeArchiveExtractor {
    fn extract_safe(&self, archive_path: &Path, dest_dir: &Path) -> Result<(), LauncherError> {
        let lower = archive_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        if lower.ends_with(".zip") {
            Self::extract_zip(archive_path, dest_dir)
        } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            Self::extract_tar_gz(archive_path, dest_dir)
        } else {
            Err(LauncherError::Archive(format!(
                "Unsupported archive format: {lower}"
            )))
        }
    }
}
