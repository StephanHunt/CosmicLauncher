use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::application::catalog_sync::CatalogSyncService;
use crate::application::events::{AppCommand, AppEvent};
use crate::application::install_service::InstallService;
use crate::application::launch_service::LaunchService;
use crate::application::update_service::{
    is_newer_version, list_local_versions, pick_latest_release_for_channel, rollback_app,
};
use crate::domain::entities::{AppEntry, LauncherSettings};
use crate::domain::enums::{LogLevel, ReleaseChannel};
use crate::domain::ports::{ProcessPort, StorePort};
use crate::infrastructure::hub_client::HubClient;
use crate::infrastructure::os_platform::available_disk_bytes;
use crate::infrastructure::paths::LauncherPaths;
use crate::infrastructure::sqlite_store::SqliteStore;

pub struct CoordinatorDeps {
    pub paths: LauncherPaths,
    pub store: Arc<SqliteStore>,
    pub hub: Arc<HubClient>,
    pub catalog_sync: Arc<CatalogSyncService>,
    pub installer: Arc<InstallService>,
    pub launcher: Arc<LaunchService>,
    pub process: Arc<dyn ProcessPort>,
}

pub async fn run(
    deps: CoordinatorDeps,
    mut cmd_rx: mpsc::UnboundedReceiver<AppCommand>,
    event_tx: mpsc::UnboundedSender<AppEvent>,
    egui_ctx: egui::Context,
) {
    let emit: Arc<dyn Fn(AppEvent) + Send + Sync> = Arc::new(move |ev: AppEvent| {
        let _ = event_tx.send(ev);
        egui_ctx.request_repaint();
    });

    let catalog_state: Arc<Mutex<Vec<AppEntry>>> = Arc::new(Mutex::new(Vec::new()));
    let active_cancels: Arc<Mutex<HashMap<String, CancellationToken>>> =
        Arc::new(Mutex::new(HashMap::new()));

    let mut poll_tick = tokio::time::interval(Duration::from_secs(3));
    let mut auto_check_elapsed_secs: u64 = 0;

    loop {
        tokio::select! {
            _ = poll_tick.tick() => {
                let exited = deps.launcher.poll_exited();
                for slug in exited {
                    emit(AppEvent::ProcessStateChanged { slug: slug.clone(), pid: None });
                    emit(AppEvent::ConsoleLog {
                        level: LogLevel::Info,
                        msg: format!("{slug} exited."),
                    });
                }

                auto_check_elapsed_secs = auto_check_elapsed_secs.saturating_add(3);
                if let Ok(settings) = deps.store.load_settings() {
                    if settings.auto_check_minutes > 0
                        && auto_check_elapsed_secs >= settings.auto_check_minutes * 60
                    {
                        auto_check_elapsed_secs = 0;
                        spawn_catalog_sync(
                            Arc::clone(&deps.catalog_sync),
                            Arc::clone(&catalog_state),
                            Arc::clone(&emit),
                            settings.github_fallback,
                            false,
                        );
                    }
                }
            }
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                match cmd {
                    AppCommand::LoadInitialState => {
                        emit(AppEvent::ConsoleLog {
                            level: LogLevel::Info,
                            msg: "CosmicLauncher engine initialized (100% Rust).".to_string(),
                        });
                        if let Ok(settings) = deps.store.load_settings() {
                            emit(AppEvent::SettingsLoaded(settings));
                        }
                        if let Ok(installed) = deps.store.list_installed() {
                            for app in &installed {
                                let versions = list_local_versions(&deps.paths, &app.slug);
                                emit(AppEvent::LocalVersionsLoaded {
                                    slug: app.slug.clone(),
                                    versions,
                                });
                            }
                            emit(AppEvent::InstalledUpdated { installed });
                        }
                        emit(AppEvent::DiskFreeUpdated(available_disk_bytes(deps.paths.base_dir())));
                    }
                    AppCommand::SyncCatalog { force_github_fallback } => {
                        let allow_gh = deps
                            .store
                            .load_settings()
                            .map(|s| s.github_fallback)
                            .unwrap_or(true);
                        emit(AppEvent::ConsoleLog {
                            level: LogLevel::Info,
                            msg: if force_github_fallback {
                                "Checking GitHub Releases directly...".to_string()
                            } else {
                                "Syncing catalog from Web Hub...".to_string()
                            },
                        });
                        spawn_catalog_sync(
                            Arc::clone(&deps.catalog_sync),
                            Arc::clone(&catalog_state),
                            Arc::clone(&emit),
                            allow_gh,
                            force_github_fallback,
                        );
                    }
                    AppCommand::InstallOrUpdate { slug, tag, allow_missing_digest } => {
                        if deps.launcher.is_running(&slug) {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("{slug} is currently running; close it before updating."),
                            });
                            continue;
                        }
                        let maybe_app = catalog_state
                            .lock()
                            .ok()
                            .and_then(|list| list.iter().find(|a| a.slug == slug).cloned());
                        let Some(app) = maybe_app else {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("App {slug} not found in catalog."),
                            });
                            continue;
                        };
                        let token = CancellationToken::new();
                        if let Ok(mut map) = active_cancels.lock() {
                            if map.contains_key(&slug) {
                                emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Warn,
                                    msg: format!("Download already in progress for {slug}."),
                                });
                                continue;
                            }
                            map.insert(slug.clone(), token.clone());
                        }
                        let create_shortcuts = deps
                            .store
                            .load_settings()
                            .map(|s| s.create_shortcuts)
                            .unwrap_or(false);

                        let installer = Arc::clone(&deps.installer);
                        let store = Arc::clone(&deps.store);
                        let paths = deps.paths.clone();
                        let cancels = Arc::clone(&active_cancels);
                        let emit_task = Arc::clone(&emit);

                        tokio::spawn(async move {
                            let emit_inner = Arc::clone(&emit_task);
                            let res = installer
                                .install_or_update(
                                    &app,
                                    &tag,
                                    allow_missing_digest,
                                    create_shortcuts,
                                    token,
                                    move |ev| emit_inner(ev),
                                )
                                .await;

                            if let Ok(mut map) = cancels.lock() {
                                map.remove(&app.slug);
                            }

                            match res {
                                Ok(Some(_)) => {
                                    if let Ok(installed) = store.list_installed() {
                                        emit_task(AppEvent::InstalledUpdated { installed });
                                    }
                                    emit_task(AppEvent::LocalVersionsLoaded {
                                        slug: app.slug.clone(),
                                        versions: list_local_versions(&paths, &app.slug),
                                    });
                                    emit_task(AppEvent::DiskFreeUpdated(available_disk_bytes(paths.base_dir())));
                                    emit_task(AppEvent::DownloadFinished {
                                        slug: app.slug,
                                        tag,
                                        ok: true,
                                    });
                                }
                                Ok(None) => {
                                    emit_task(AppEvent::DownloadFinished {
                                        slug: app.slug,
                                        tag,
                                        ok: false,
                                    });
                                }
                                Err(err) => {
                                    emit_task(AppEvent::ConsoleLog {
                                        level: LogLevel::Error,
                                        msg: format!("Install failed for {}: {err}", app.name),
                                    });
                                    emit_task(AppEvent::DownloadFinished {
                                        slug: app.slug,
                                        tag,
                                        ok: false,
                                    });
                                }
                            }
                        });
                    }
                    AppCommand::CancelDownload { slug } => {
                        if let Ok(map) = active_cancels.lock() {
                            if let Some(token) = map.get(&slug) {
                                token.cancel();
                                emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Warn,
                                    msg: format!("Cancelling download for {slug}..."),
                                });
                            }
                        }
                    }
                    AppCommand::VerifyInstalled { slug } => {
                        let installer = Arc::clone(&deps.installer);
                        let emit_task = Arc::clone(&emit);
                        tokio::task::spawn_blocking(move || match installer.verify_installed(&slug) {
                            Ok((ok, filename, expected, actual)) => {
                                emit_task(AppEvent::ConsoleLog {
                                    level: if ok { LogLevel::Ok } else { LogLevel::Error },
                                    msg: if ok {
                                        format!("SHA-256 match confirmed for {filename}")
                                    } else {
                                        format!("SHA-256 MISMATCH for {filename}!")
                                    },
                                });
                                emit_task(AppEvent::VerifyResult {
                                    slug,
                                    ok,
                                    filename,
                                    expected,
                                    actual,
                                });
                            }
                            Err(err) => emit_task(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Verification failed for {slug}: {err}"),
                            }),
                        });
                    }
                    AppCommand::Rollback { slug, target_tag } => {
                        if deps.launcher.is_running(&slug) {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("{slug} is currently running; close it before rolling back."),
                            });
                            continue;
                        }
                        match rollback_app(&deps.paths, deps.store.as_ref(), &slug, &target_tag) {
                            Ok(_) => {
                                emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Ok,
                                    msg: format!("Rolled back {slug} to {target_tag}."),
                                });
                                if let Ok(installed) = deps.store.list_installed() {
                                    emit(AppEvent::InstalledUpdated { installed });
                                }
                            }
                            Err(err) => emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Rollback failed: {err}"),
                            }),
                        }
                    }
                    AppCommand::Launch { slug } => {
                        let prelaunch = deps
                            .store
                            .load_settings()
                            .map(|s| s.prelaunch_verify)
                            .unwrap_or(false);
                        match deps.launcher.launch(&slug, prelaunch) {
                            Ok(pid) => {
                                emit(AppEvent::ProcessStateChanged {
                                    slug: slug.clone(),
                                    pid: Some(pid),
                                });
                                emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Ok,
                                    msg: format!("Launched {slug} (PID {pid})."),
                                });
                            }
                            Err(err) => emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Failed to launch {slug}: {err}"),
                            }),
                        }
                    }
                    AppCommand::Uninstall { slug } => {
                        if deps.launcher.is_running(&slug) {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("{slug} is currently running; close it before uninstalling."),
                            });
                            continue;
                        }
                        match deps.installer.uninstall(&slug) {
                            Ok(()) => {
                                emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Ok,
                                    msg: format!("Uninstalled {slug}."),
                                });
                                if let Ok(installed) = deps.store.list_installed() {
                                    emit(AppEvent::InstalledUpdated { installed });
                                }
                                emit(AppEvent::LocalVersionsLoaded {
                                    slug,
                                    versions: Vec::new(),
                                });
                                emit(AppEvent::DiskFreeUpdated(available_disk_bytes(deps.paths.base_dir())));
                            }
                            Err(err) => emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Uninstall failed: {err}"),
                            }),
                        }
                    }
                    AppCommand::UpdateAll => {
                        let apps_snap = catalog_state.lock().map(|g| g.clone()).unwrap_or_default();
                        let installed = deps.store.list_installed().unwrap_or_default();
                        let mut targets = Vec::new();
                        for inst in installed {
                            if let Some(app) = apps_snap.iter().find(|a| a.slug == inst.slug) {
                                let ch = ReleaseChannel::from_str_lossy(&inst.channel);
                                if let Some(rel) = pick_latest_release_for_channel(app, ch) {
                                    if is_newer_version(&inst.tag, &rel.tag, ch) {
                                        targets.push((app.clone(), rel.tag.clone()));
                                    }
                                }
                            }
                        }
                        if targets.is_empty() {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Ok,
                                msg: "All installed apps are up to date.".to_string(),
                            });
                        } else {
                            let create_shortcuts = deps
                                .store
                                .load_settings()
                                .map(|s| s.create_shortcuts)
                                .unwrap_or(false);
                            for (app, tag) in targets {
                                if deps.launcher.is_running(&app.slug) {
                                    emit(AppEvent::ConsoleLog {
                                        level: LogLevel::Warn,
                                        msg: format!("Skipping {}: currently running.", app.name),
                                    });
                                    continue;
                                }
                                let token = CancellationToken::new();
                                if let Ok(mut map) = active_cancels.lock() {
                                    if map.contains_key(&app.slug) {
                                        continue;
                                    }
                                    map.insert(app.slug.clone(), token.clone());
                                }
                                let installer = Arc::clone(&deps.installer);
                                let store = Arc::clone(&deps.store);
                                let paths = deps.paths.clone();
                                let cancels = Arc::clone(&active_cancels);
                                let emit_task = Arc::clone(&emit);
                                tokio::spawn(async move {
                                    let emit_inner = Arc::clone(&emit_task);
                                    let res = installer
                                        .install_or_update(&app, &tag, false, create_shortcuts, token, move |ev| {
                                            emit_inner(ev)
                                        })
                                        .await;
                                    if let Ok(mut map) = cancels.lock() {
                                        map.remove(&app.slug);
                                    }
                                    let ok = matches!(res, Ok(Some(_)));
                                    if let Err(err) = res {
                                        emit_task(AppEvent::ConsoleLog {
                                            level: LogLevel::Error,
                                            msg: format!("Update failed for {}: {err}", app.name),
                                        });
                                    } else if ok {
                                        if let Ok(list) = store.list_installed() {
                                            emit_task(AppEvent::InstalledUpdated { installed: list });
                                        }
                                        emit_task(AppEvent::LocalVersionsLoaded {
                                            slug: app.slug.clone(),
                                            versions: list_local_versions(&paths, &app.slug),
                                        });
                                    }
                                    emit_task(AppEvent::DownloadFinished {
                                        slug: app.slug,
                                        tag,
                                        ok,
                                    });
                                });
                            }
                        }
                    }
                    AppCommand::UpdateAppConfig { slug, channel, auto_update } => {
                        if let Ok(Some(mut inst)) = deps.store.get_installed(&slug) {
                            inst.channel = channel.as_str().to_string();
                            inst.auto_update = auto_update;
                            if deps.store.upsert_installed(&inst).is_ok() {
                                if let Ok(installed) = deps.store.list_installed() {
                                    emit(AppEvent::InstalledUpdated { installed });
                                }
                                emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Ok,
                                    msg: format!(
                                        "Updated {slug} config (channel: {}, auto-update: {}).",
                                        channel.label(),
                                        if auto_update { "on" } else { "off" }
                                    ),
                                });
                            }
                        }
                    }
                    AppCommand::LoadLocalVersions { slug } => {
                        let versions = list_local_versions(&deps.paths, &slug);
                        emit(AppEvent::LocalVersionsLoaded { slug, versions });
                    }
                    AppCommand::SaveSetting { key, value } => {
                        if let Err(err) = deps.store.set_setting(&key, &value) {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Failed to save setting {key}: {err}"),
                            });
                            continue;
                        }
                        if key == "hub_base_url" {
                            deps.hub.set_base_url(&value);
                        }
                        let settings: LauncherSettings =
                            deps.store.load_settings().unwrap_or_default();
                        emit(AppEvent::SettingsLoaded(settings));
                    }
                    AppCommand::TogglePortable { enable } => {
                        if let Some(flag_path) = deps.paths.portable_flag_path() {
                            let res = if enable {
                                std::fs::write(&flag_path, b"")
                            } else if flag_path.exists() {
                                std::fs::remove_file(&flag_path)
                            } else {
                                Ok(())
                            };
                            match res {
                                Ok(()) => emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Warn,
                                    msg: if enable {
                                        "Enabled portable.flag. Restart CosmicLauncher to apply.".to_string()
                                    } else {
                                        "Removed portable.flag. Restart CosmicLauncher to apply.".to_string()
                                    },
                                }),
                                Err(err) => emit(AppEvent::ConsoleLog {
                                    level: LogLevel::Error,
                                    msg: format!("Failed to update portable.flag: {err}"),
                                }),
                            }
                        }
                    }
                    AppCommand::OpenFolder { slug } => {
                        let target = deps.paths.app_dir(&slug);
                        let path = if target.exists() {
                            target
                        } else {
                            deps.paths.base_dir().to_path_buf()
                        };
                        if let Err(err) = deps.process.reveal_in_file_manager(&path) {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Failed to open folder: {err}"),
                            });
                        }
                    }
                    AppCommand::OpenUrl { url } => {
                        if let Err(err) = deps.process.reveal_in_file_manager(std::path::Path::new(&url)) {
                            emit(AppEvent::ConsoleLog {
                                level: LogLevel::Error,
                                msg: format!("Failed to open URL: {err}"),
                            });
                        }
                    }
                }
            }
        }
    }
}

fn spawn_catalog_sync(
    catalog_sync: Arc<CatalogSyncService>,
    catalog_state: Arc<Mutex<Vec<AppEntry>>>,
    emit: Arc<dyn Fn(AppEvent) + Send + Sync>,
    allow_github_fallback: bool,
    force_github_fallback: bool,
) {
    tokio::spawn(async move {
        match catalog_sync
            .sync(allow_github_fallback, force_github_fallback)
            .await
        {
            Ok(outcome) => {
                if let Ok(mut guard) = catalog_state.lock() {
                    *guard = outcome.apps.clone();
                }
                let src = if outcome.used_github_fallback {
                    "GitHub Releases fallback"
                } else if outcome.from_cache {
                    "local cache"
                } else {
                    "Web Hub"
                };
                emit(AppEvent::ConsoleLog {
                    level: if outcome.offline {
                        LogLevel::Warn
                    } else {
                        LogLevel::Ok
                    },
                    msg: format!("Synced catalog ({} apps) from {src}.", outcome.apps.len()),
                });
                let icons = catalog_sync.cache_icons(&outcome.apps).await;
                for (slug, path) in icons {
                    emit(AppEvent::IconCached { slug, path });
                }
                emit(AppEvent::CatalogUpdated {
                    apps: outcome.apps,
                    from_cache: outcome.from_cache,
                    offline: outcome.offline,
                });
            }
            Err(err) => emit(AppEvent::ConsoleLog {
                level: LogLevel::Error,
                msg: format!("Catalog sync failed: {err}"),
            }),
        }
    });
}
