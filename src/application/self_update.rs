use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::domain::errors::LauncherError;

pub fn cleanup_old_binary() {
    let Ok(current) = std::env::current_exe() else {
        return;
    };
    let old = PathBuf::from(format!("{}.old", current.to_string_lossy()));
    if old.exists() {
        for _ in 0..5 {
            if fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
}

pub fn apply_self_update(new_artifact_path: &Path) -> Result<(), LauncherError> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        let current = std::env::current_exe()?;
        let old = PathBuf::from(format!("{}.old", current.to_string_lossy()));
        let _ = fs::remove_file(&old);

        fs::rename(&current, &old)?;
        if let Err(err) = fs::copy(new_artifact_path, &current) {
            let _ = fs::rename(&old, &current);
            return Err(err.into());
        }

        Command::new(&current)
            .arg("--cleanup-old")
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map_err(|e| LauncherError::Os(format!("Failed to relaunch updated app: {e}")))?;

        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        let current = std::env::current_exe()?;
        let app_bundle = current
            .ancestors()
            .find(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("app"))
                    .unwrap_or(false)
            })
            .ok_or_else(|| LauncherError::Os("Unable to locate running .app bundle".to_string()))?;

        let pid = std::process::id();
        let script_path = std::env::temp_dir().join("cosmiclauncher-self-update.sh");
        let script = format!(
            "#!/bin/sh\n\
             while kill -0 {pid} 2>/dev/null; do sleep 0.2; done\n\
             rm -rf \"{dest}\"\n\
             mv \"{src}\" \"{dest}\"\n\
             open -a \"{dest}\"\n",
            pid = pid,
            src = new_artifact_path.to_string_lossy(),
            dest = app_bundle.to_string_lossy(),
        );
        fs::write(&script_path, script)?;
        Command::new("sh")
            .arg(&script_path)
            .spawn()
            .map_err(|e| LauncherError::Os(format!("Failed to run macOS updater helper: {e}")))?;
        Ok(())
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = new_artifact_path;
        Err(LauncherError::Os(
            "Self-update is not supported on this platform yet".to_string(),
        ))
    }
}
