use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::entities::{
    InstallHistoryEntry, InstalledApp, LauncherSettings, DEFAULT_AUTO_CHECK_MINUTES,
    DEFAULT_HUB_BASE_URL,
};
use crate::domain::errors::LauncherError;
use crate::domain::ports::StorePort;

pub struct SqliteStore {
    conn: Mutex<Connection>,
}

impl SqliteStore {
    pub fn open(db_path: &Path) -> Result<Self, LauncherError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| LauncherError::Database(format!("Failed to open launcher.db: {e}")))?;

        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<(), LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS installed_apps (
               slug             TEXT PRIMARY KEY,
               version          TEXT NOT NULL,
               tag              TEXT NOT NULL,
               channel          TEXT NOT NULL DEFAULT 'stable',
               install_dir      TEXT NOT NULL,
               executable_path  TEXT NOT NULL,
               installed_sha256 TEXT NOT NULL,
               previous_tag     TEXT,
               auto_update      INTEGER NOT NULL DEFAULT 1,
               installed_at     TEXT NOT NULL,
               updated_at       TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS install_history (
               id          INTEGER PRIMARY KEY AUTOINCREMENT,
               slug        TEXT NOT NULL,
               action      TEXT NOT NULL,
               from_tag    TEXT,
               to_tag      TEXT,
               status      TEXT NOT NULL,
               detail      TEXT NOT NULL DEFAULT '',
               created_at  TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS settings (
               key   TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );",
        )
        .map_err(|e| LauncherError::Database(format!("Failed to initialize schema: {e}")))?;

        let defaults = [
            ("hub_base_url", DEFAULT_HUB_BASE_URL),
            ("auto_check_minutes", "60"),
            ("github_fallback", "true"),
            ("prelaunch_verify", "false"),
            ("create_shortcuts", "false"),
        ];
        for (k, v) in defaults {
            conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                params![k, v],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        }
        Ok(())
    }

    pub fn load_settings(&self) -> Result<LauncherSettings, LauncherError> {
        let hub_base_url = self
            .get_setting("hub_base_url")?
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_HUB_BASE_URL.to_string());
        let auto_check_minutes = self
            .get_setting("auto_check_minutes")?
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(DEFAULT_AUTO_CHECK_MINUTES);
        let github_fallback = self
            .get_setting("github_fallback")?
            .map(|s| s == "true" || s == "1")
            .unwrap_or(true);
        let prelaunch_verify = self
            .get_setting("prelaunch_verify")?
            .map(|s| s == "true" || s == "1")
            .unwrap_or(false);
        let create_shortcuts = self
            .get_setting("create_shortcuts")?
            .map(|s| s == "true" || s == "1")
            .unwrap_or(false);

        Ok(LauncherSettings {
            hub_base_url,
            auto_check_minutes,
            github_fallback,
            prelaunch_verify,
            create_shortcuts,
        })
    }
}

fn map_installed_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstalledApp> {
    let install_dir: String = row.get(4)?;
    let executable_path: String = row.get(5)?;
    let auto_update_int: i64 = row.get(8)?;
    Ok(InstalledApp {
        slug: row.get(0)?,
        version: row.get(1)?,
        tag: row.get(2)?,
        channel: row.get(3)?,
        install_dir: PathBuf::from(install_dir),
        executable_path: PathBuf::from(executable_path),
        installed_sha256: row.get(6)?,
        previous_tag: row.get(7)?,
        auto_update: auto_update_int != 0,
        installed_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

impl StorePort for SqliteStore {
    fn list_installed(&self) -> Result<Vec<InstalledApp>, LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        let mut stmt = conn
            .prepare(
                "SELECT slug, version, tag, channel, install_dir, executable_path,
                        installed_sha256, previous_tag, auto_update, installed_at, updated_at
                 FROM installed_apps
                 ORDER BY slug ASC",
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], map_installed_row)
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(|e| LauncherError::Database(e.to_string()))?);
        }
        Ok(list)
    }

    fn get_installed(&self, slug: &str) -> Result<Option<InstalledApp>, LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.query_row(
            "SELECT slug, version, tag, channel, install_dir, executable_path,
                    installed_sha256, previous_tag, auto_update, installed_at, updated_at
             FROM installed_apps
             WHERE slug = ?1",
            params![slug],
            map_installed_row,
        )
        .optional()
        .map_err(|e| LauncherError::Database(e.to_string()))
    }

    fn upsert_installed(&self, app: &InstalledApp) -> Result<(), LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.execute(
            "INSERT INTO installed_apps (
                slug, version, tag, channel, install_dir, executable_path,
                installed_sha256, previous_tag, auto_update, installed_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(slug) DO UPDATE SET
                version = excluded.version,
                tag = excluded.tag,
                channel = excluded.channel,
                install_dir = excluded.install_dir,
                executable_path = excluded.executable_path,
                installed_sha256 = excluded.installed_sha256,
                previous_tag = excluded.previous_tag,
                auto_update = excluded.auto_update,
                updated_at = excluded.updated_at",
            params![
                app.slug,
                app.version,
                app.tag,
                app.channel,
                app.install_dir.to_string_lossy().to_string(),
                app.executable_path.to_string_lossy().to_string(),
                app.installed_sha256,
                app.previous_tag,
                if app.auto_update { 1i64 } else { 0i64 },
                app.installed_at,
                app.updated_at,
            ],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    fn remove_installed(&self, slug: &str) -> Result<(), LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.execute("DELETE FROM installed_apps WHERE slug = ?1", params![slug])
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    fn append_history(
        &self,
        slug: &str,
        action: &str,
        from_tag: Option<&str>,
        to_tag: Option<&str>,
        status: &str,
        detail: &str,
    ) -> Result<(), LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.execute(
            "INSERT INTO install_history (slug, action, from_tag, to_tag, status, detail, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                slug,
                action,
                from_tag,
                to_tag,
                status,
                detail,
                Utc::now().to_rfc3339(),
            ],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    fn list_history(
        &self,
        slug: Option<&str>,
        limit: usize,
    ) -> Result<Vec<InstallHistoryEntry>, LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        let limit_i64 = limit.min(500) as i64;
        let mut list = Vec::new();

        if let Some(s) = slug {
            let mut stmt = conn
                .prepare(
                    "SELECT id, slug, action, from_tag, to_tag, status, detail, created_at
                     FROM install_history
                     WHERE slug = ?1
                     ORDER BY id DESC
                     LIMIT ?2",
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![s, limit_i64], |r| {
                    Ok(InstallHistoryEntry {
                        id: r.get(0)?,
                        slug: r.get(1)?,
                        action: r.get(2)?,
                        from_tag: r.get(3)?,
                        to_tag: r.get(4)?,
                        status: r.get(5)?,
                        detail: r.get(6)?,
                        created_at: r.get(7)?,
                    })
                })
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            for row in rows {
                list.push(row.map_err(|e| LauncherError::Database(e.to_string()))?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, slug, action, from_tag, to_tag, status, detail, created_at
                     FROM install_history
                     ORDER BY id DESC
                     LIMIT ?1",
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![limit_i64], |r| {
                    Ok(InstallHistoryEntry {
                        id: r.get(0)?,
                        slug: r.get(1)?,
                        action: r.get(2)?,
                        from_tag: r.get(3)?,
                        to_tag: r.get(4)?,
                        status: r.get(5)?,
                        detail: r.get(6)?,
                        created_at: r.get(7)?,
                    })
                })
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            for row in rows {
                list.push(row.map_err(|e| LauncherError::Database(e.to_string()))?);
            }
        }

        Ok(list)
    }

    fn get_setting(&self, key: &str) -> Result<Option<String>, LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| LauncherError::Database(e.to_string()))
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<(), LauncherError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| LauncherError::Database("Database lock poisoned".to_string()))?;

        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }
}
