use std::path::{Path, PathBuf};
use std::process::Command;

use crate::domain::enums::OsPlatform;
use crate::domain::errors::LauncherError;
use crate::domain::ports::ProcessPort;

#[derive(Debug, Default, Clone, Copy)]
pub struct OsPlatformRunner;

pub fn current_os_platform() -> OsPlatform {
    if cfg!(target_os = "windows") {
        OsPlatform::Windows
    } else if cfg!(target_os = "macos") {
        OsPlatform::Macos
    } else {
        OsPlatform::Linux
    }
}

pub fn current_os_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "WIN 10/11"
    } else if cfg!(target_os = "macos") {
        "MACOS"
    } else {
        "LINUX"
    }
}

pub fn current_arch() -> &'static str {
    std::env::consts::ARCH
}

/// Deterministic executable discovery matching Section 4.4 rules.
pub fn discover_executable(version_dir: &Path, slug: &str) -> Result<PathBuf, LauncherError> {
    if cfg!(target_os = "windows") {
        discover_executable_windows(version_dir, slug)
    } else if cfg!(target_os = "macos") {
        discover_executable_macos(version_dir, slug)
    } else {
        discover_executable_unix(version_dir, slug)
    }
}

pub fn discover_executable_windows(
    version_dir: &Path,
    slug: &str,
) -> Result<PathBuf, LauncherError> {
    let target_name = format!("{slug}.exe");

    let is_valid_exe = |p: &Path| -> bool {
        if !p.is_file() {
            return false;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        let lower = name.to_ascii_lowercase();
        lower.ends_with(".exe")
            && !lower.contains("unins")
            && !lower.contains("setup")
            && !lower.contains("installer")
    };

    let is_helper_exe = |p: &Path| -> bool {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        let lower = name.to_ascii_lowercase();
        lower.contains("elevated")
            || lower.contains("launcher")
            || lower.contains("directlook")
            || lower.contains("helper")
            || lower.contains("updater")
            || lower.contains("crash")
    };

    let mut dirs_by_depth: Vec<Vec<PathBuf>> = vec![vec![version_dir.to_path_buf()]];
    for _depth in 0..2 {
        let mut next_level = Vec::new();
        if let Some(current_level) = dirs_by_depth.last() {
            for dir in current_level {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    let mut subdirs: Vec<PathBuf> = entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_dir())
                        .collect();
                    subdirs.sort();
                    next_level.extend(subdirs);
                }
            }
        }
        if next_level.is_empty() {
            break;
        }
        dirs_by_depth.push(next_level);
    }

    let collect_valid_exes = |level: &[PathBuf]| -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        for dir in level {
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut dir_exes: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| is_valid_exe(p))
                    .collect();
                dir_exes.sort();
                candidates.extend(dir_exes);
            }
        }
        candidates
    };

    let levels_exes: Vec<Vec<PathBuf>> = dirs_by_depth
        .iter()
        .map(|level| collect_valid_exes(level))
        .collect();

    // 1. Exact case-insensitive <slug>.exe match (shallowest depth first).
    for exes in &levels_exes {
        if let Some(found) = exes.iter().find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case(&target_name))
                .unwrap_or(false)
        }) {
            return Ok(found.clone());
        }
    }

    // 2. First valid non-helper .exe (shallowest depth first).
    for exes in &levels_exes {
        if let Some(found) = exes.iter().find(|p| !is_helper_exe(p)) {
            return Ok(found.clone());
        }
    }

    // 3. First valid .exe fallback (shallowest depth first).
    for exes in levels_exes {
        if let Some(found) = exes.into_iter().next() {
            return Ok(found);
        }
    }

    Err(LauncherError::ExecutableNotFound(
        version_dir.to_string_lossy().to_string(),
    ))
}

#[allow(dead_code)]
fn discover_executable_macos(version_dir: &Path, slug: &str) -> Result<PathBuf, LauncherError> {
    let find_app = |dir: &Path| -> Option<PathBuf> {
        let mut apps: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("app"))
                        .unwrap_or(false)
            })
            .collect();
        apps.sort();
        apps.into_iter().next()
    };

    if let Some(app) = find_app(version_dir) {
        return Ok(app);
    }

    if let Ok(entries) = std::fs::read_dir(version_dir) {
        let mut subdirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for sub in subdirs {
            if let Some(app) = find_app(&sub) {
                return Ok(app);
            }
        }
    }

    discover_executable_unix(version_dir, slug)
}

#[allow(dead_code)]
fn discover_executable_unix(version_dir: &Path, slug: &str) -> Result<PathBuf, LauncherError> {
    let exact = version_dir.join(slug);
    if exact.is_file() {
        return Ok(exact);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(entries) = std::fs::read_dir(version_dir) {
            let mut candidates: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.metadata()
                            .map(|m| m.permissions().mode() & 0o111 != 0)
                            .unwrap_or(false)
                })
                .collect();
            candidates.sort();
            if let Some(first) = candidates.into_iter().next() {
                return Ok(first);
            }
        }
    }

    Err(LauncherError::ExecutableNotFound(
        version_dir.to_string_lossy().to_string(),
    ))
}

#[cfg(windows)]
pub fn available_disk_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_available: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;

    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_available,
            &mut total_bytes,
            &mut total_free,
        )
    };
    if ok != 0 {
        Some(free_available)
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn available_disk_bytes(path: &Path) -> Option<u64> {
    let output = Command::new("df").arg("-k").arg(path).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let data_line = text.lines().nth(1)?;
    let kb_str = data_line.split_whitespace().nth(3)?;
    kb_str.parse::<u64>().ok().map(|kb| kb.saturating_mul(1024))
}

impl ProcessPort for OsPlatformRunner {
    fn launch_detached(&self, exe_path: &Path, work_dir: &Path) -> Result<u32, LauncherError> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

            let child = Command::new(exe_path)
                .current_dir(work_dir)
                .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
                .spawn()
                .map_err(|e| LauncherError::Os(format!("Failed to launch app: {e}")))?;
            Ok(child.id())
        }

        #[cfg(target_os = "macos")]
        {
            if exe_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("app"))
                .unwrap_or(false)
            {
                let child = Command::new("open")
                    .arg("-a")
                    .arg(exe_path)
                    .spawn()
                    .map_err(|e| LauncherError::Os(format!("Failed to open .app bundle: {e}")))?;
                return Ok(child.id());
            }
            let child = Command::new(exe_path)
                .current_dir(work_dir)
                .spawn()
                .map_err(|e| LauncherError::Os(format!("Failed to launch app: {e}")))?;
            Ok(child.id())
        }

        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let child = Command::new(exe_path)
                .current_dir(work_dir)
                .spawn()
                .map_err(|e| LauncherError::Os(format!("Failed to launch app: {e}")))?;
            Ok(child.id())
        }
    }

    fn is_pid_running(&self, pid: u32) -> bool {
        if pid == 0 {
            return false;
        }

        #[cfg(windows)]
        {
            const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
            const STILL_ACTIVE: u32 = 259;

            #[link(name = "kernel32")]
            extern "system" {
                fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> isize;
                fn GetExitCodeProcess(handle: isize, exit_code: *mut u32) -> i32;
                fn CloseHandle(handle: isize) -> i32;
            }

            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if handle == 0 {
                    return false;
                }
                let mut code: u32 = 0;
                let ok = GetExitCodeProcess(handle, &mut code);
                CloseHandle(handle);
                ok != 0 && code == STILL_ACTIVE
            }
        }

        #[cfg(not(windows))]
        {
            Command::new("kill")
                .args(["-0", &pid.to_string()])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
    }

    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), LauncherError> {
        #[cfg(windows)]
        {
            Command::new("explorer")
                .arg(path)
                .spawn()
                .map_err(|e| LauncherError::Os(format!("Failed to open Explorer: {e}")))?;
            Ok(())
        }
        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .arg(path)
                .spawn()
                .map_err(|e| LauncherError::Os(format!("Failed to open Finder: {e}")))?;
            Ok(())
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            Command::new("xdg-open")
                .arg(path)
                .spawn()
                .map_err(|e| LauncherError::Os(format!("Failed to open file manager: {e}")))?;
            Ok(())
        }
    }

    fn create_shortcut(&self, app_name: &str, target_exe: &Path) -> Result<(), LauncherError> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;

            let safe_name: String = app_name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
                .collect();
            let esc = |s: &str| s.replace('\'', "''");
            let work_dir = target_exe
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();

            let script = format!(
                "$WshShell = New-Object -ComObject WScript.Shell; \
                 $Programs = [Environment]::GetFolderPath('Programs'); \
                 $Shortcut = $WshShell.CreateShortcut((Join-Path $Programs '{}.lnk')); \
                 $Shortcut.TargetPath = '{}'; \
                 $Shortcut.WorkingDirectory = '{}'; \
                 $Shortcut.Save()",
                esc(&safe_name),
                esc(&target_exe.to_string_lossy()),
                esc(&work_dir),
            );

            let status = Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| LauncherError::Os(format!("Failed to create shortcut: {e}")))?;

            if !status.success() {
                return Err(LauncherError::Os(
                    "Shortcut creation returned non-zero status".to_string(),
                ));
            }
            Ok(())
        }

        #[cfg(target_os = "macos")]
        {
            let home = std::env::var("HOME")
                .map_err(|_| LauncherError::Os("HOME environment variable missing".to_string()))?;
            let apps_dir = PathBuf::from(home).join("Applications");
            std::fs::create_dir_all(&apps_dir)?;
            let link = apps_dir.join(format!("{app_name}.app"));
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(target_exe, &link)
                .map_err(|e| LauncherError::Os(format!("Failed to symlink app: {e}")))?;
            Ok(())
        }

        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (app_name, target_exe);
            Ok(())
        }
    }
}
