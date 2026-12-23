use std::collections::HashMap;
use std::time::Duration;

use reqwest::header::ACCEPT;
use serde::Deserialize;

use crate::domain::entities::{ReleaseArtifact, ReleaseEntry};
use crate::domain::enums::{OsPlatform, ReleaseSource};
use crate::domain::errors::LauncherError;
use crate::infrastructure::downloader::APP_USER_AGENT;

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    id: u64,
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

pub struct GitHubClient {
    client: reqwest::Client,
}

impl GitHubClient {
    pub fn new() -> Result<Self, LauncherError> {
        let client = reqwest::Client::builder()
            .user_agent(APP_USER_AGENT)
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| LauncherError::Network(format!("Failed to build GitHub client: {e}")))?;
        Ok(Self { client })
    }

    pub async fn fetch_releases(
        &self,
        app_slug: &str,
        github_repo: &str,
    ) -> Result<Vec<ReleaseEntry>, LauncherError> {
        let repo = github_repo.trim().trim_matches('/');
        if !repo.contains('/') {
            return Err(LauncherError::Network(format!(
                "Invalid GitHub repository slug: {github_repo}"
            )));
        }

        let url = format!("https://api.github.com/repos/{repo}/releases?per_page=10");
        let resp = self
            .client
            .get(&url)
            .header(ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| LauncherError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(LauncherError::Network(format!(
                "GitHub API returned HTTP {} for {repo}",
                resp.status()
            )));
        }

        let gh_releases: Vec<GhRelease> = resp
            .json()
            .await
            .map_err(|e| LauncherError::Network(format!("Invalid GitHub JSON: {e}")))?;

        let mut results = Vec::new();
        let mut latest_marked = false;

        for rel in gh_releases {
            if rel.draft {
                continue;
            }
            let body = rel.body.clone().unwrap_or_default();
            let body_hashes = extract_sha256_from_body(&body);
            let mut sums_hashes = HashMap::new();

            for asset in &rel.assets {
                let lower = asset.name.to_ascii_lowercase();
                if lower.contains("sha256sum") || lower.ends_with(".sha256") {
                    if let Ok(text_resp) = self.client.get(&asset.browser_download_url).send().await
                    {
                        if text_resp.status().is_success() {
                            if let Ok(text) = text_resp.text().await {
                                sums_hashes.extend(parse_sha256sums(&text));
                            }
                        }
                    }
                }
            }

            let mut artifacts = Vec::new();
            for asset in rel.assets {
                let lower = asset.name.to_ascii_lowercase();
                if lower.contains("sha256sum") || lower.ends_with(".sha256") {
                    continue;
                }
                let platform = infer_platform(&lower);
                let sha256 = asset
                    .digest
                    .as_deref()
                    .and_then(|d| d.strip_prefix("sha256:").or(Some(d)))
                    .filter(|s| s.len() == 64)
                    .map(str::to_ascii_lowercase)
                    .or_else(|| sums_hashes.get(&lower).cloned())
                    .or_else(|| body_hashes.get(&lower).cloned())
                    .unwrap_or_default();

                let recommended = lower.ends_with(".zip")
                    || lower.ends_with(".tar.gz")
                    || lower.ends_with(".dmg");

                artifacts.push(ReleaseArtifact {
                    id: format!("{}-{}", rel.id, asset.name),
                    filename: asset.name.clone(),
                    platform,
                    url: asset.browser_download_url,
                    size_label: format_size_mb(asset.size),
                    sha256,
                    recommended,
                    description: None,
                });
            }

            let is_latest = !latest_marked && !rel.prerelease;
            if is_latest {
                latest_marked = true;
            }

            let published_at = rel.published_at.or(rel.created_at).unwrap_or_default();
            let version = rel.tag_name.trim_start_matches(['v', 'V']).to_string();

            results.push(ReleaseEntry {
                id: format!("{app_slug}-{}", rel.tag_name),
                app_slug: app_slug.to_string(),
                tag: rel.tag_name.clone(),
                version,
                title: rel.name.unwrap_or_else(|| rel.tag_name.clone()),
                notes: body,
                published_at: published_at.clone(),
                is_latest,
                source: ReleaseSource::Github,
                artifacts,
                created_at: published_at.clone(),
                updated_at: published_at,
            });
        }

        Ok(results)
    }
}

fn infer_platform(lower_filename: &str) -> OsPlatform {
    if lower_filename.contains("universal") {
        OsPlatform::Universal
    } else if lower_filename.contains("mac")
        || lower_filename.contains("darwin")
        || lower_filename.contains("apple")
        || lower_filename.ends_with(".dmg")
    {
        OsPlatform::Macos
    } else if lower_filename.contains("linux") || lower_filename.ends_with(".appimage") {
        OsPlatform::Linux
    } else if lower_filename.contains("win") || lower_filename.ends_with(".exe") {
        OsPlatform::Windows
    } else {
        OsPlatform::Universal
    }
}

fn format_size_mb(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn parse_sha256sums(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            let clean_name = name.trim_start_matches('*').to_ascii_lowercase();
            map.insert(clean_name, hash.to_ascii_lowercase());
        }
    }
    map
}

fn extract_sha256_from_body(body: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in body.lines() {
        let tokens: Vec<&str> = line
            .split(|c: char| c.is_whitespace() || c == '`' || c == ':' || c == '|')
            .filter(|t| !t.is_empty())
            .collect();
        let hash = tokens
            .iter()
            .find(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()));
        let file = tokens.iter().find(|t| {
            let l = t.to_ascii_lowercase();
            l.ends_with(".zip")
                || l.ends_with(".exe")
                || l.ends_with(".tar.gz")
                || l.ends_with(".dmg")
        });
        if let (Some(h), Some(f)) = (hash, file) {
            map.insert(f.to_ascii_lowercase(), h.to_ascii_lowercase());
        }
    }
    map
}
