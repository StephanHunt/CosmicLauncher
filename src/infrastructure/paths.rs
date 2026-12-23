use std::path::{Path, PathBuf};

use directories::BaseDirs;

use crate::domain::errors::LauncherError;

#[derive(Debug, Clone)]
pub struct LauncherPaths {
    base_dir: PathBuf,
    exe_dir: Option<PathBuf>,
    is_portable: bool,
}

impl LauncherPaths {
    pub fn resolve() -> Result<Self, LauncherError> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));

        if let Some(dir) = &exe_dir {
            if dir.join("portable.flag").exists() {
                return Ok(Self {
                    base_dir: dir.join("data"),
                    exe_dir: Some(dir.clone()),
                    is_portable: true,
                });
            }
        }

        let base_dirs = BaseDirs::new()
            .ok_or_else(|| LauncherError::Os("Unable to resolve OS data directory".to_string()))?;

        let root = if cfg!(target_os = "windows") {
            base_dirs.data_local_dir().join("CosmicLauncher")
        } else {
            base_dirs.data_dir().join("CosmicLauncher")
        };

        Ok(Self {
            base_dir: root,
            exe_dir,
            is_portable: false,
        })
    }

    pub fn from_base_dir(base_dir: PathBuf, is_portable: bool) -> Self {
        Self {
            base_dir,
            exe_dir: None,
            is_portable,
        }
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn is_portable(&self) -> bool {
        self.is_portable
    }

    pub fn portable_flag_path(&self) -> Option<PathBuf> {
        self.exe_dir.as_ref().map(|d| d.join("portable.flag"))
    }

    pub fn apps_dir(&self) -> PathBuf {
        self.base_dir.join("apps")
    }

    pub fn app_dir(&self, slug: &str) -> PathBuf {
        self.apps_dir().join(slug)
    }

    pub fn app_versions_dir(&self, slug: &str) -> PathBuf {
        self.app_dir(slug).join("versions")
    }

    pub fn app_version_dir(&self, slug: &str, tag: &str) -> PathBuf {
        self.app_versions_dir(slug).join(sanitize_segment(tag))
    }

    pub fn current_pointer_path(&self, slug: &str) -> PathBuf {
        self.app_dir(slug).join("current.json")
    }

    pub fn icons_dir(&self) -> PathBuf {
        self.base_dir.join("cache").join("icons")
    }

    pub fn icon_path(&self, slug: &str) -> PathBuf {
        self.icons_dir()
            .join(format!("{}.png", sanitize_segment(slug)))
    }

    pub fn staging_dir(&self) -> PathBuf {
        self.base_dir.join(".staging")
    }

    pub fn db_path(&self) -> PathBuf {
        self.base_dir.join("launcher.db")
    }

    pub fn catalog_cache_path(&self) -> PathBuf {
        self.base_dir.join("catalog-cache.json")
    }

    pub fn catalog_etag_path(&self) -> PathBuf {
        self.base_dir.join("catalog-etag.txt")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.base_dir.join("logs")
    }

    pub fn ensure_dirs(&self) -> Result<(), LauncherError> {
        for dir in [
            self.base_dir.clone(),
            self.apps_dir(),
            self.icons_dir(),
            self.staging_dir(),
            self.logs_dir(),
        ] {
            std::fs::create_dir_all(&dir)?;
        }
        Ok(())
    }
}

pub fn sanitize_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "unknown".to_string()
    } else {
        cleaned
    }
}
