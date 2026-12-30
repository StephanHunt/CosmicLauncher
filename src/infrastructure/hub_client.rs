use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{ETAG, IF_NONE_MATCH};
use reqwest::StatusCode;

use crate::domain::entities::{AppEntry, HubCatalogResponse};
use crate::domain::errors::LauncherError;
use crate::domain::ports::{CatalogFetchResult, CatalogPort};
use crate::infrastructure::downloader::APP_USER_AGENT;
use crate::infrastructure::paths::LauncherPaths;
use crate::infrastructure::verifier::StrictVerifier;

pub struct HubClient {
    client: reqwest::Client,
    base_url: Arc<RwLock<String>>,
    paths: LauncherPaths,
}

impl HubClient {
    pub fn new(base_url: String, paths: LauncherPaths) -> Result<Self, LauncherError> {
        let client = reqwest::Client::builder()
            .user_agent(APP_USER_AGENT)
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| LauncherError::Network(format!("Failed to build hub client: {e}")))?;

        Ok(Self {
            client,
            base_url: Arc::new(RwLock::new(base_url.trim_end_matches('/').to_string())),
            paths,
        })
    }

    pub fn set_base_url(&self, base_url: &str) {
        if let Ok(mut guard) = self.base_url.write() {
            *guard = base_url.trim_end_matches('/').to_string();
        }
    }

    pub fn base_url(&self) -> String {
        self.base_url
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| crate::domain::entities::DEFAULT_HUB_BASE_URL.to_string())
    }

    pub fn read_cached_etag(&self) -> Option<String> {
        std::fs::read_to_string(self.paths.catalog_etag_path())
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn read_cached_catalog(&self) -> Result<Vec<AppEntry>, LauncherError> {
        let raw = std::fs::read_to_string(self.paths.catalog_cache_path())?;
        let parsed: HubCatalogResponse = serde_json::from_str(&raw)
            .map_err(|e| LauncherError::Network(format!("Invalid cached catalog JSON: {e}")))?;
        Ok(parsed.apps)
    }

    fn write_cache(&self, body: &str, etag: Option<&str>) -> Result<(), LauncherError> {
        let cache_path = self.paths.catalog_cache_path();
        if let Some(parent) = cache_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = cache_path.with_extension("json.tmp");
        std::fs::write(&tmp, body)?;
        let _ = std::fs::remove_file(&cache_path);
        std::fs::rename(&tmp, &cache_path)?;

        if let Some(tag) = etag {
            let etag_path = self.paths.catalog_etag_path();
            let _ = std::fs::write(etag_path, tag.trim());
        }
        Ok(())
    }

    pub async fn cache_app_icon(&self, app: &AppEntry) -> Result<PathBuf, LauncherError> {
        let icon = app.icon.trim();
        if icon.is_empty() {
            return Err(LauncherError::Network("Empty icon URL".to_string()));
        }

        let full_url = if icon.starts_with('/') {
            format!("{}{}", self.base_url(), icon)
        } else {
            icon.to_string()
        };

        StrictVerifier::validate_icon_url_static(&full_url)?;

        let target = self.paths.icon_path(&app.slug);
        let url_meta = target.with_extension("url");
        if let Ok(meta) = std::fs::metadata(&target) {
            let cached_url = std::fs::read_to_string(&url_meta).unwrap_or_default();
            if meta.len() > 0 && cached_url.trim() == full_url {
                return Ok(target);
            }
        }

        let resp = self
            .client
            .get(&full_url)
            .send()
            .await
            .map_err(|e| LauncherError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(LauncherError::Network(format!(
                "Icon fetch failed with HTTP {}",
                resp.status()
            )));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| LauncherError::Network(e.to_string()))?;

        if bytes.is_empty() {
            return Err(LauncherError::Network(
                "Downloaded icon is empty".to_string(),
            ));
        }

        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let tmp = target.with_extension("png.tmp");
        tokio::fs::write(&tmp, &bytes).await?;
        let _ = tokio::fs::remove_file(&target).await;
        tokio::fs::rename(&tmp, &target).await?;
        let _ = tokio::fs::write(&url_meta, &full_url).await;

        Ok(target)
    }
}

#[async_trait]
impl CatalogPort for HubClient {
    async fn fetch_catalog(
        &self,
        cached_etag: Option<&str>,
    ) -> Result<CatalogFetchResult, LauncherError> {
        let url = format!("{}/api/apps", self.base_url());
        let mut req = self.client.get(&url);
        if let Some(etag) = cached_etag {
            if !etag.trim().is_empty() {
                req = req.header(IF_NONE_MATCH, etag.trim());
            }
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(err) => {
                if let Ok(apps) = self.read_cached_catalog() {
                    return Ok(CatalogFetchResult {
                        apps,
                        etag: self.read_cached_etag(),
                        from_cache: true,
                    });
                }
                return Err(LauncherError::Network(err.to_string()));
            }
        };

        if resp.status() == StatusCode::NOT_MODIFIED {
            let apps = self.read_cached_catalog()?;
            return Ok(CatalogFetchResult {
                apps,
                etag: cached_etag
                    .map(str::to_string)
                    .or_else(|| self.read_cached_etag()),
                from_cache: true,
            });
        }

        if !resp.status().is_success() {
            let status = resp.status();
            if let Ok(apps) = self.read_cached_catalog() {
                return Ok(CatalogFetchResult {
                    apps,
                    etag: self.read_cached_etag(),
                    from_cache: true,
                });
            }
            return Err(LauncherError::Network(format!(
                "Hub API returned HTTP {status}"
            )));
        }

        let etag = resp
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let body = resp
            .text()
            .await
            .map_err(|e| LauncherError::Network(e.to_string()))?;

        let parsed: HubCatalogResponse = serde_json::from_str(&body)
            .map_err(|e| LauncherError::Network(format!("Invalid catalog JSON: {e}")))?;

        let _ = self.write_cache(&body, etag.as_deref());

        Ok(CatalogFetchResult {
            apps: parsed.apps,
            etag,
            from_cache: false,
        })
    }
}
