use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::domain::errors::LauncherError;
use crate::domain::ports::{ProcessPort, StorePort, VerifierPort};

pub struct LaunchService {
    store: Arc<dyn StorePort>,
    process: Arc<dyn ProcessPort>,
    verifier: Arc<dyn VerifierPort>,
    running_pids: Mutex<HashMap<String, u32>>,
}

impl LaunchService {
    pub fn new(
        store: Arc<dyn StorePort>,
        process: Arc<dyn ProcessPort>,
        verifier: Arc<dyn VerifierPort>,
    ) -> Self {
        Self {
            store,
            process,
            verifier,
            running_pids: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_running(&self, slug: &str) -> bool {
        let maybe_pid = self
            .running_pids
            .lock()
            .ok()
            .and_then(|map| map.get(slug).copied());

        let Some(pid) = maybe_pid else {
            return false;
        };

        if self.process.is_pid_running(pid) {
            true
        } else {
            if let Ok(mut map) = self.running_pids.lock() {
                map.remove(slug);
            }
            false
        }
    }

    pub fn launch(&self, slug: &str, prelaunch_verify: bool) -> Result<u32, LauncherError> {
        let installed = self
            .store
            .get_installed(slug)?
            .ok_or_else(|| LauncherError::ExecutableNotFound(format!("{slug} is not installed")))?;

        if !installed.executable_path.exists() {
            return Err(LauncherError::ExecutableNotFound(
                installed.executable_path.to_string_lossy().to_string(),
            ));
        }

        if prelaunch_verify
            && !installed.installed_sha256.trim().is_empty()
            && installed.executable_path.is_file()
        {
            let actual = self
                .verifier
                .compute_file_sha256(&installed.executable_path)?;
            let name = installed
                .executable_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(slug);
            self.verifier
                .verify_sha256(name, &installed.installed_sha256, &actual)?;
        }

        let work_dir = installed
            .executable_path
            .parent()
            .unwrap_or(&installed.install_dir);

        let pid = self
            .process
            .launch_detached(&installed.executable_path, work_dir)?;

        if let Ok(mut map) = self.running_pids.lock() {
            map.insert(slug.to_string(), pid);
        }

        Ok(pid)
    }

    pub fn poll_exited(&self) -> Vec<String> {
        let Ok(mut map) = self.running_pids.lock() else {
            return Vec::new();
        };
        let mut exited = Vec::new();
        map.retain(|slug, pid| {
            let alive = self.process.is_pid_running(*pid);
            if !alive {
                exited.push(slug.clone());
            }
            alive
        });
        exited
    }
}
