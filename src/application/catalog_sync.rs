use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::entities::AppEntry;
use crate::domain::errors::LauncherError;
use crate::domain::ports::CatalogPort;
use crate::infrastructure::github_client::GitHubClient;
use crate::infrastructure::hub_client::HubClient;

pub struct CatalogSyncOutcome {
    pub apps: Vec<AppEntry>,
    pub from_cache: bool,
    pub offline: bool,
    pub used_github_fallback: bool,
}

pub struct CatalogSyncService {
    hub: Arc<HubClient>,
    github: Arc<GitHubClient>,
}

impl CatalogSyncService {
    pub fn new(hub: Arc<HubClient>, github: Arc<GitHubClient>) -> Self {
        Self { hub, github }
    }

    pub async fn sync(
        &self,
        allow_github_fallback: bool,
        force_github_fallback: bool,
    ) -> Result<CatalogSyncOutcome, LauncherError> {
        let cached_etag = self.hub.read_cached_etag();
        let mut offline = false;
        let from_cache;
        let mut used_github_fallback = false;

        let mut apps = match self.hub.fetch_catalog(cached_etag.as_deref()).await {
            Ok(res) => {
                from_cache = res.from_cache;
                res.apps
            }
            Err(_err) => {
                offline = true;
                match self.hub.read_cached_catalog() {
                    Ok(cached) => {
                        from_cache = true;
                        cached
                    }
                    Err(_) => {
                        from_cache = false;
                        crate::domain::seed::default_seed_catalog()
                    }
                }
            }
        };

        if allow_github_fallback && (force_github_fallback || (offline && !apps.is_empty())) {
            for app in &mut apps {
                if app.github_repo.trim().is_empty() {
                    continue;
                }
                if force_github_fallback || app.releases.is_empty() {
                    if let Ok(releases) = self
                        .github
                        .fetch_releases(&app.slug, &app.github_repo)
                        .await
                    {
                        if !releases.is_empty() {
                            app.latest_release = releases
                                .iter()
                                .find(|r| r.is_latest)
                                .cloned()
                                .or_else(|| releases.first().cloned());
                            app.releases = releases;
                            used_github_fallback = true;
                            offline = false;
                        }
                    }
                }
            }
        }

        apps.sort_by_key(|a| (a.sort_order, a.name.clone()));

        Ok(CatalogSyncOutcome {
            apps,
            from_cache,
            offline,
            used_github_fallback,
        })
    }

    pub async fn cache_icons(&self, apps: &[AppEntry]) -> Vec<(String, PathBuf)> {
        let mut cached = Vec::new();
        for app in apps {
            if let Ok(path) = self.hub.cache_app_icon(app).await {
                cached.push((app.slug.clone(), path));
            }
        }
        cached
    }
}
