use std::fs::{self, File};
use std::io::Write;

use cosmiclauncher::application::update_service::{
    filter_library_apps, is_newer_version, read_current_pointer, rollback_app,
    select_artifact_for_platform, write_current_pointer_atomic,
};
use cosmiclauncher::domain::entities::{CurrentPointer, HubCatalogResponse, ReleaseArtifact};
use cosmiclauncher::domain::enums::{AppStatus, OsPlatform, ReleaseChannel};
use cosmiclauncher::domain::errors::LauncherError;
use cosmiclauncher::domain::ports::{ArchivePort, StorePort, VerifierPort};
use cosmiclauncher::infrastructure::archive::SafeArchiveExtractor;
use cosmiclauncher::infrastructure::os_platform::discover_executable_windows;
use cosmiclauncher::infrastructure::paths::LauncherPaths;
use cosmiclauncher::infrastructure::sqlite_store::SqliteStore;
use cosmiclauncher::infrastructure::verifier::StrictVerifier;

const LIVE_API_FIXTURE: &str = r#"{
  "apps": [
    {
      "slug": "febre",
      "name": "Febre",
      "tagline": "Real-time voice & text AI assistant, native to your desktop.",
      "description": "A lightweight desktop AI assistant built 100% in Rust.",
      "category": "AI Assistant",
      "status": "available",
      "icon": "/assets/febre.png",
      "tech_stack": "100% Rust",
      "platforms": ["windows", "macos"],
      "github_repo": "StephanHunt/Febre",
      "featured": true,
      "sort_order": 2,
      "features": [
        {
          "title": "Real-time Voice & DSP",
          "description": "Two-way Gemini Live WebSocket audio via cpal."
        }
      ],
      "docs": {
        "intro": "Type / in Febre's composer.",
        "commands": [{ "cmd": "/help", "desc": "Show all commands" }],
        "shortcuts": ["Ctrl+K / Ctrl+M — Open Model Gateway picker"],
        "dataPaths": ["%APPDATA%\\Febre\\febre.db — Sessions & daily quota"],
        "buildCmdWindows": "cargo build --release",
        "buildCmdMacos": "cargo build --release"
      },
      "releases": [
        {
          "id": "febre-v0.2.0",
          "app_slug": "febre",
          "tag": "v0.2.0",
          "version": "0.2.0",
          "title": "Provider-Aware /thinking, Smart Apps & Clipboard",
          "notes": "- Added /thinking command.",
          "published_at": "2026-12-01T00:00:00.000Z",
          "is_latest": true,
          "source": "manual",
          "artifacts": [
            {
              "id": "zip",
              "filename": "Febre-v0.2.0-win64.zip",
              "platform": "windows",
              "url": "https://github.com/StephanHunt/Febre/releases/download/v0.2.0/Febre-v0.2.0-win64.zip",
              "sizeLabel": "4.83 MB",
              "sha256": "e1b5f80063dae862e3c1ad820b4017027180f703b0b6b9e7f51e5e48a241b71c",
              "recommended": true,
              "description": "Complete portable bundle."
            }
          ],
          "created_at": "2026-12-01T00:00:00.000Z",
          "updated_at": "2026-12-01T00:00:00.000Z"
        }
      ],
      "latestRelease": {
        "id": "febre-v0.2.0",
        "app_slug": "febre",
        "tag": "v0.2.0",
        "version": "0.2.0",
        "title": "Provider-Aware /thinking, Smart Apps & Clipboard",
        "notes": "- Added /thinking command.",
        "published_at": "2026-12-01T00:00:00.000Z",
        "is_latest": true,
        "source": "manual",
        "artifacts": [
          {
            "id": "zip",
            "filename": "Febre-v0.2.0-win64.zip",
            "platform": "windows",
            "url": "https://github.com/StephanHunt/Febre/releases/download/v0.2.0/Febre-v0.2.0-win64.zip",
            "sizeLabel": "4.83 MB",
            "sha256": "e1b5f80063dae862e3c1ad820b4017027180f703b0b6b9e7f51e5e48a241b71c",
            "recommended": true,
            "description": "Complete portable bundle."
          }
        ],
        "created_at": "2026-12-01T00:00:00.000Z",
        "updated_at": "2026-12-01T00:00:00.000Z"
      },
      "created_at": "2026-12-01T00:00:00.000Z",
      "updated_at": "2026-12-01T00:00:00.000Z"
    }
  ]
}"#;

#[test]
fn catalog_deserialization_matches_live_api() {
    let parsed: HubCatalogResponse = serde_json::from_str(LIVE_API_FIXTURE).expect("valid fixture");
    assert_eq!(parsed.apps.len(), 1);
    let app = &parsed.apps[0];
    assert_eq!(app.slug, "febre");
    assert_eq!(app.status, AppStatus::Available);
    assert_eq!(app.tech_stack, "100% Rust");
    assert_eq!(app.github_repo, "StephanHunt/Febre");
    assert_eq!(app.docs.data_paths.len(), 1);
    assert_eq!(
        app.docs.build_cmd_windows.as_deref(),
        Some("cargo build --release")
    );
    assert_eq!(
        app.docs.build_cmd_macos.as_deref(),
        Some("cargo build --release")
    );
    let latest = app.latest_release.as_ref().expect("latestRelease present");
    assert!(latest.is_latest);
    assert_eq!(latest.tag, "v0.2.0");
    assert_eq!(latest.artifacts[0].size_label, "4.83 MB");
    assert!(latest.artifacts[0].recommended);
}

#[test]
fn sha256_verify_accepts_match_and_rejects_mismatch() {
    let verifier = StrictVerifier;
    let hash = "e1b5f80063dae862e3c1ad820b4017027180f703b0b6b9e7f51e5e48a241b71c";
    assert!(verifier
        .verify_sha256("febre.zip", &hash.to_uppercase(), hash)
        .is_ok());

    let err = verifier
        .verify_sha256("febre.zip", hash, "deadbeef")
        .expect_err("mismatch must fail");
    assert!(matches!(err, LauncherError::HashMismatch { .. }));

    let missing = verifier
        .verify_sha256("febre.zip", "   ", hash)
        .expect_err("empty digest must require confirmation");
    assert!(matches!(missing, LauncherError::MissingDigest { .. }));
}

#[test]
fn url_allowlist_blocks_http_and_unknown_hosts() {
    let verifier = StrictVerifier;
    assert!(verifier
        .validate_download_url(
            "https://github.com/StephanHunt/Febre/releases/download/v0.2.0/Febre.zip"
        )
        .is_ok());
    assert!(verifier
        .validate_download_url("https://objects.githubusercontent.com/file.zip")
        .is_ok());
    assert!(verifier
        .validate_download_url("https://release-assets.githubusercontent.com/file.zip")
        .is_ok());
    assert!(verifier
        .validate_download_url("https://cosmiclauncher.febrix.workers.dev/assets/febre.png")
        .is_ok());

    assert!(matches!(
        verifier.validate_download_url("http://github.com/StephanHunt/Febre/releases/file.zip"),
        Err(LauncherError::UntrustedUrl(_))
    ));
    assert!(matches!(
        verifier.validate_download_url("https://evil.example/payload.exe"),
        Err(LauncherError::UntrustedUrl(_))
    ));
}

#[test]
fn zip_slip_entry_is_rejected() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let zip_path = tmp.path().join("evil.zip");
    let dest_dir = tmp.path().join("extract");
    fs::create_dir_all(&dest_dir).expect("create extract dir");

    {
        let file = File::create(&zip_path).expect("create zip");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("../evil.txt", options)
            .expect("start evil entry");
        writer.write_all(b"pwned").expect("write evil entry");
        writer.finish().expect("finish zip");
    }

    let extractor = SafeArchiveExtractor;
    let err = extractor
        .extract_safe(&zip_path, &dest_dir)
        .expect_err("zip slip must be rejected");
    assert!(matches!(err, LauncherError::Archive(_)));
    assert!(!tmp.path().join("evil.txt").exists());
}

#[test]
fn semver_update_detection() {
    assert!(is_newer_version("v0.2.0", "v0.2.1", ReleaseChannel::Stable));
    assert!(!is_newer_version(
        "v0.2.0",
        "v0.2.0",
        ReleaseChannel::Stable
    ));
    assert!(!is_newer_version(
        "v0.2.1",
        "v0.2.0",
        ReleaseChannel::Stable
    ));
    assert!(!is_newer_version(
        "v0.2.0",
        "v0.3.0-beta.1",
        ReleaseChannel::Stable
    ));
    assert!(is_newer_version(
        "v0.2.0",
        "v0.3.0-beta.1",
        ReleaseChannel::Beta
    ));
}

#[test]
fn atomic_current_json_switch_and_rollback() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = LauncherPaths::from_base_dir(tmp.path().to_path_buf(), false);
    paths.ensure_dirs().expect("ensure dirs");
    let store = SqliteStore::open(&paths.db_path()).expect("open sqlite");

    let v1_dir = paths.app_version_dir("febre", "v0.1.0");
    let v2_dir = paths.app_version_dir("febre", "v0.2.0");
    fs::create_dir_all(&v1_dir).expect("v1 dir");
    fs::create_dir_all(&v2_dir).expect("v2 dir");
    fs::write(v1_dir.join("febre.exe"), b"v1").expect("v1 exe");
    fs::write(v2_dir.join("febre.exe"), b"v2").expect("v2 exe");

    let app_dir = paths.app_dir("febre");
    let p1 = CurrentPointer {
        slug: "febre".to_string(),
        active_tag: "v0.1.0".to_string(),
        previous_tag: None,
        executable_rel_path: "febre.exe".to_string(),
        sha256: "aaa".to_string(),
        updated_at: "2026-12-01T00:00:00Z".to_string(),
    };
    write_current_pointer_atomic(&app_dir, &p1).expect("write v1 pointer");
    assert_eq!(
        read_current_pointer(&app_dir)
            .expect("read p1")
            .expect("some p1")
            .active_tag,
        "v0.1.0"
    );

    let p2 = CurrentPointer {
        slug: "febre".to_string(),
        active_tag: "v0.2.0".to_string(),
        previous_tag: Some("v0.1.0".to_string()),
        executable_rel_path: "febre.exe".to_string(),
        sha256: "bbb".to_string(),
        updated_at: "2026-12-02T00:00:00Z".to_string(),
    };
    write_current_pointer_atomic(&app_dir, &p2).expect("write v2 pointer");
    assert_eq!(
        read_current_pointer(&app_dir)
            .expect("read p2")
            .expect("some p2")
            .active_tag,
        "v0.2.0"
    );

    let rolled = rollback_app(&paths, &store, "febre", "v0.1.0").expect("rollback to v0.1.0");
    assert_eq!(rolled.tag, "v0.1.0");
    assert_eq!(
        read_current_pointer(&app_dir)
            .expect("read rolled pointer")
            .expect("some rolled")
            .active_tag,
        "v0.1.0"
    );
    let stored = store
        .get_installed("febre")
        .expect("get installed")
        .expect("stored");
    assert_eq!(stored.tag, "v0.1.0");
}

#[test]
fn artifact_selection_windows_and_macos() {
    let win_exe = ReleaseArtifact {
        id: "exe".to_string(),
        filename: "febre.exe".to_string(),
        platform: OsPlatform::Windows,
        url: "https://github.com/a/b/febre.exe".to_string(),
        size_label: "9 MB".to_string(),
        sha256: String::new(),
        recommended: false,
        description: None,
    };
    let win_zip = ReleaseArtifact {
        id: "zip".to_string(),
        filename: "Febre-v0.2.0-win64.zip".to_string(),
        platform: OsPlatform::Windows,
        url: "https://github.com/a/b/Febre.zip".to_string(),
        size_label: "4 MB".to_string(),
        sha256: String::new(),
        recommended: true,
        description: None,
    };
    let mac_x64 = ReleaseArtifact {
        id: "mac-x64".to_string(),
        filename: "Febre-v0.2.0-macos-x86_64.tar.gz".to_string(),
        platform: OsPlatform::Macos,
        url: "https://github.com/a/b/x64.tar.gz".to_string(),
        size_label: "5 MB".to_string(),
        sha256: String::new(),
        recommended: true,
        description: None,
    };
    let mac_arm = ReleaseArtifact {
        id: "mac-arm".to_string(),
        filename: "Febre-v0.2.0-macos-arm64.tar.gz".to_string(),
        platform: OsPlatform::Macos,
        url: "https://github.com/a/b/arm64.tar.gz".to_string(),
        size_label: "5 MB".to_string(),
        sha256: String::new(),
        recommended: true,
        description: None,
    };
    let list = vec![win_exe, win_zip, mac_x64, mac_arm];

    let win_pick =
        select_artifact_for_platform(&list, OsPlatform::Windows, "x86_64").expect("win pick");
    assert_eq!(win_pick.id, "zip");

    let mac_pick =
        select_artifact_for_platform(&list, OsPlatform::Macos, "aarch64").expect("mac arm pick");
    assert_eq!(mac_pick.id, "mac-arm");
}

#[test]
fn sqlite_store_roundtrip_and_executable_discovery() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let store = SqliteStore::open(&tmp.path().join("launcher.db")).expect("open db");
    store
        .set_setting("auto_check_minutes", "30")
        .expect("set setting");
    assert_eq!(
        store
            .get_setting("auto_check_minutes")
            .expect("get")
            .as_deref(),
        Some("30")
    );
    store
        .append_history("febre", "install", None, Some("v0.2.0"), "ok", "test")
        .expect("history");
    let hist = store.list_history(Some("febre"), 10).expect("list history");
    assert_eq!(hist.len(), 1);

    let app_dir = tmp.path().join("app");
    fs::create_dir_all(app_dir.join("sub")).expect("mkdir");
    fs::write(app_dir.join("unins000.exe"), b"u").expect("unins");
    fs::write(app_dir.join("sub").join("febre.exe"), b"f").expect("exe");
    let found = discover_executable_windows(&app_dir, "febre").expect("discover");
    assert_eq!(
        found.file_name().and_then(|n| n.to_str()),
        Some("febre.exe")
    );
}

#[test]
fn library_filter_excludes_self_cosmiclauncher() {
    let json = r#"{
      "apps": [
        { "slug": "cosmiclauncher", "name": "CosmicLauncher", "tagline": "Hub", "status": "available" },
        { "slug": "febre", "name": "Febre", "tagline": "AI", "status": "available" },
        { "slug": "cosmicfiles", "name": "CosmicFiles", "tagline": "Files", "status": "coming_soon" }
      ]
    }"#;
    let parsed: HubCatalogResponse = serde_json::from_str(json).expect("valid catalog");
    let lib = filter_library_apps(&parsed.apps);
    let slugs: Vec<&str> = lib.iter().map(|a| a.slug.as_str()).collect();
    assert_eq!(slugs, vec!["febre", "cosmicfiles"]);
}
