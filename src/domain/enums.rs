use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AppStatus {
    Available,
    Beta,
    ComingSoon,
}

impl AppStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Available => "AVAILABLE",
            Self::Beta => "BETA",
            Self::ComingSoon => "COMING SOON",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum OsPlatform {
    Windows,
    Macos,
    Linux,
    Universal,
}

impl OsPlatform {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Windows => "Win 10/11",
            Self::Macos => "macOS",
            Self::Linux => "Linux",
            Self::Universal => "Universal",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseSource {
    #[default]
    Manual,
    Github,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseChannel {
    #[default]
    Stable,
    Beta,
}

impl ReleaseChannel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "beta" => Self::Beta,
            _ => Self::Stable,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Stable => "STABLE",
            Self::Beta => "BETA",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaskPhase {
    Downloading,
    Verifying,
    Extracting,
    Switching,
}

impl TaskPhase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Downloading => "DOWNLOADING",
            Self::Verifying => "VERIFYING SHA-256",
            Self::Extracting => "EXTRACTING",
            Self::Switching => "SWITCHING",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Ok,
    Warn,
    Error,
}
