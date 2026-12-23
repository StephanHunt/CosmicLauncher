#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use tokio::sync::mpsc;
use tracing_subscriber::EnvFilter;

use cosmiclauncher::application::catalog_sync::CatalogSyncService;
use cosmiclauncher::application::coordinator::{self, CoordinatorDeps};
use cosmiclauncher::application::events::{AppCommand, AppEvent};
use cosmiclauncher::application::install_service::InstallService;
use cosmiclauncher::application::launch_service::LaunchService;
use cosmiclauncher::application::self_update;
use cosmiclauncher::domain::ports::{
    ArchivePort, DownloadPort, ProcessPort, StorePort, VerifierPort,
};
use cosmiclauncher::infrastructure::archive::SafeArchiveExtractor;
use cosmiclauncher::infrastructure::downloader::HttpDownloader;
use cosmiclauncher::infrastructure::github_client::GitHubClient;
use cosmiclauncher::infrastructure::hub_client::HubClient;
use cosmiclauncher::infrastructure::os_platform::OsPlatformRunner;
use cosmiclauncher::infrastructure::paths::LauncherPaths;
use cosmiclauncher::infrastructure::sqlite_store::SqliteStore;
use cosmiclauncher::infrastructure::verifier::StrictVerifier;
use cosmiclauncher::presentation::app::CosmicLauncherApp;
use cosmiclauncher::presentation::theme;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == "--cleanup-old") {
        self_update::cleanup_old_binary();
    }

    let paths = LauncherPaths::resolve()?;
    paths.ensure_dirs()?;

    let file_appender = tracing_appender::rolling::never(paths.logs_dir(), "launcher.log");
    let (non_blocking, _log_guard) = tracing_appender::non_blocking(file_appender);
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();

    // Create the single Tokio runtime BEFORE calling eframe::run_native.
    let rt = tokio::runtime::Runtime::new()?;
    let rt_handle = rt.handle().clone();

    let store = Arc::new(SqliteStore::open(&paths.db_path())?);
    let initial_settings = store.load_settings()?;

    let hub = Arc::new(HubClient::new(
        initial_settings.hub_base_url.clone(),
        paths.clone(),
    )?);
    let github = Arc::new(GitHubClient::new()?);
    let downloader: Arc<dyn DownloadPort> = Arc::new(HttpDownloader::new()?);
    let verifier: Arc<dyn VerifierPort> = Arc::new(StrictVerifier);
    let archive: Arc<dyn ArchivePort> = Arc::new(SafeArchiveExtractor);
    let process: Arc<dyn ProcessPort> = Arc::new(OsPlatformRunner);
    let store_trait: Arc<dyn StorePort> = store.clone();

    let catalog_sync = Arc::new(CatalogSyncService::new(Arc::clone(&hub), github));
    let installer = Arc::new(InstallService::new(
        paths.clone(),
        Arc::clone(&store_trait),
        downloader,
        Arc::clone(&verifier),
        archive,
        Arc::clone(&process),
    ));
    let launcher = Arc::new(LaunchService::new(
        store_trait,
        Arc::clone(&process),
        verifier,
    ));

    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<AppCommand>();
    let (event_tx, event_rx) = mpsc::unbounded_channel::<AppEvent>();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1040.0, 660.0])
        .with_min_inner_size([860.0, 540.0])
        .with_title("CosmicLauncher");

    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/cosmiclauncher.png"))
    {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let deps = CoordinatorDeps {
        paths: paths.clone(),
        store,
        hub,
        catalog_sync,
        installer,
        launcher,
        process,
    };

    let base_dir_label = paths.base_dir().to_string_lossy().to_string();
    let is_portable = paths.is_portable();
    let startup_cmd_tx = cmd_tx.clone();

    let run_res = eframe::run_native(
        "CosmicLauncher",
        options,
        Box::new(move |cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            theme::apply_theme(&cc.egui_ctx);

            let egui_ctx = cc.egui_ctx.clone();
            rt_handle.spawn(coordinator::run(deps, cmd_rx, event_tx, egui_ctx));

            let _ = startup_cmd_tx.send(AppCommand::LoadInitialState);
            let _ = startup_cmd_tx.send(AppCommand::SyncCatalog {
                force_github_fallback: false,
            });

            Ok(Box::new(CosmicLauncherApp::new(
                &cc.egui_ctx,
                cmd_tx,
                event_rx,
                base_dir_label,
                is_portable,
                initial_settings,
            )))
        }),
    );

    drop(rt);
    run_res.map_err(|e| -> Box<dyn std::error::Error> { e.to_string().into() })
}
