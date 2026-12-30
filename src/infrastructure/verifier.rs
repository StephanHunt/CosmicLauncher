use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use url::Url;

use crate::domain::errors::LauncherError;
use crate::domain::ports::VerifierPort;

pub const ALLOWED_DOWNLOAD_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "cosmiclauncher.febrix.workers.dev",
];

pub const ALLOWED_ICON_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
    "cosmiclauncher.febrix.workers.dev",
];

#[derive(Debug, Default, Clone, Copy)]
pub struct StrictVerifier;

impl StrictVerifier {
    fn validate_url_against_hosts(raw_url: &str, allowed: &[&str]) -> Result<Url, LauncherError> {
        let parsed =
            Url::parse(raw_url).map_err(|_| LauncherError::UntrustedUrl(raw_url.to_string()))?;

        if parsed.scheme() != "https" {
            return Err(LauncherError::UntrustedUrl(raw_url.to_string()));
        }

        let host = parsed
            .host_str()
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| LauncherError::UntrustedUrl(raw_url.to_string()))?;

        if !allowed.iter().any(|h| *h == host) {
            return Err(LauncherError::UntrustedUrl(host));
        }

        Ok(parsed)
    }

    pub fn validate_url_static(raw_url: &str) -> Result<Url, LauncherError> {
        Self::validate_url_against_hosts(raw_url, ALLOWED_DOWNLOAD_HOSTS)
    }

    pub fn validate_icon_url_static(raw_url: &str) -> Result<Url, LauncherError> {
        Self::validate_url_against_hosts(raw_url, ALLOWED_ICON_HOSTS)
    }
}

impl VerifierPort for StrictVerifier {
    fn validate_download_url(&self, raw_url: &str) -> Result<(), LauncherError> {
        Self::validate_url_static(raw_url).map(|_| ())
    }

    fn compute_file_sha256(&self, path: &Path) -> Result<String, LauncherError> {
        let mut file = File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];

        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }

        Ok(hex::encode(hasher.finalize()))
    }

    fn verify_sha256(
        &self,
        filename: &str,
        expected: &str,
        actual: &str,
    ) -> Result<(), LauncherError> {
        let expected_norm = expected.trim().to_ascii_lowercase();
        let actual_norm = actual.trim().to_ascii_lowercase();

        if expected_norm.is_empty() {
            return Err(LauncherError::MissingDigest {
                filename: filename.to_string(),
            });
        }

        if expected_norm != actual_norm {
            return Err(LauncherError::HashMismatch {
                filename: filename.to_string(),
                expected: expected_norm,
                actual: actual_norm,
            });
        }

        Ok(())
    }
}
