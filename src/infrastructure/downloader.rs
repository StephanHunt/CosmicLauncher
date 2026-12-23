use std::path::Path;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::redirect::Policy;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::domain::errors::LauncherError;
use crate::domain::ports::{DownloadPort, DownloadProgress};
use crate::infrastructure::verifier::StrictVerifier;

pub const APP_USER_AGENT: &str = "CosmicLauncher/1.0.0";

pub struct HttpDownloader {
    client: reqwest::Client,
}

impl HttpDownloader {
    pub fn new() -> Result<Self, LauncherError> {
        let policy = Policy::custom(|attempt| {
            if attempt.previous().len() >= 10 {
                return attempt.error("Too many redirects");
            }
            if let Err(err) = StrictVerifier::validate_url_static(attempt.url().as_str()) {
                return attempt.error(err);
            }
            attempt.follow()
        });

        let client = reqwest::Client::builder()
            .user_agent(APP_USER_AGENT)
            .redirect(policy)
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| LauncherError::Network(format!("Failed to build HTTP client: {e}")))?;

        Ok(Self { client })
    }
}

#[async_trait]
impl DownloadPort for HttpDownloader {
    async fn download_to_file(
        &self,
        url: &str,
        dest_part: &Path,
        cancel: CancellationToken,
        progress_tx: mpsc::Sender<DownloadProgress>,
    ) -> Result<String, LauncherError> {
        StrictVerifier::validate_url_static(url)?;

        if let Some(parent) = dest_part.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let response = tokio::select! {
            _ = cancel.cancelled() => return Err(LauncherError::Cancelled),
            res = self.client.get(url).send() => {
                res.map_err(|e| LauncherError::Network(e.to_string()))?
            }
        };

        if !response.status().is_success() {
            return Err(LauncherError::Network(format!(
                "HTTP {} while downloading {url}",
                response.status()
            )));
        }

        let total_bytes = response.content_length();
        let mut file = tokio::fs::File::create(dest_part).await?;
        let mut hasher = Sha256::new();
        let mut stream = response.bytes_stream();
        let mut downloaded_bytes: u64 = 0;
        let started = Instant::now();
        let mut last_emit = Instant::now();

        let outcome: Result<(), LauncherError> = async {
            loop {
                let maybe_chunk = tokio::select! {
                    _ = cancel.cancelled() => return Err(LauncherError::Cancelled),
                    next = stream.next() => next,
                };

                let Some(chunk_res) = maybe_chunk else {
                    break;
                };
                let chunk = chunk_res.map_err(|e| LauncherError::Network(e.to_string()))?;
                file.write_all(&chunk).await?;
                hasher.update(&chunk);
                downloaded_bytes += chunk.len() as u64;

                if last_emit.elapsed() >= Duration::from_millis(100) {
                    let elapsed = started.elapsed().as_secs_f64().max(0.001);
                    let _ = progress_tx.try_send(DownloadProgress {
                        downloaded_bytes,
                        total_bytes,
                        bytes_per_sec: downloaded_bytes as f64 / elapsed,
                    });
                    last_emit = Instant::now();
                }
            }
            file.flush().await?;
            file.sync_all().await?;
            Ok(())
        }
        .await;

        if let Err(err) = outcome {
            drop(file);
            let _ = tokio::fs::remove_file(dest_part).await;
            return Err(err);
        }

        let elapsed = started.elapsed().as_secs_f64().max(0.001);
        let _ = progress_tx.try_send(DownloadProgress {
            downloaded_bytes,
            total_bytes: total_bytes.or(Some(downloaded_bytes)),
            bytes_per_sec: downloaded_bytes as f64 / elapsed,
        });

        Ok(hex::encode(hasher.finalize()))
    }
}
