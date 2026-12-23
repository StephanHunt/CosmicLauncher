#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("Network error: {0}")]
    Network(String),
    #[error("Blocked untrusted URL host: {0}")]
    UntrustedUrl(String),
    #[error("SHA-256 mismatch for {filename}: expected {expected}, got {actual}")]
    HashMismatch {
        filename: String,
        expected: String,
        actual: String,
    },
    #[error("Missing SHA-256 digest for {filename} (user confirmation required)")]
    MissingDigest { filename: String },
    #[error("Unsafe or corrupt archive: {0}")]
    Archive(String),
    #[error("Executable not found inside {0}")]
    ExecutableNotFound(String),
    #[error("App {0} is currently running; close it before updating or uninstalling")]
    AppRunning(String),
    #[error("Database error: {0}")]
    Database(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Cancelled by user")]
    Cancelled,
    #[error("OS error: {0}")]
    Os(String),
}
