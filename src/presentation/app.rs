use std::collections::HashMap;
use std::path::Path;

use chrono::Local;
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, TextureHandle, Vec2};
use tokio::sync::mpsc;

use crate::application::events::{AppCommand, AppEvent, ConsoleEntry};
use crate::application::update_service::{filter_library_apps, is_newer_version};
use crate::domain::entities::{AppEntry, InstalledApp, LauncherSettings};
use crate::domain::enums::{AppStatus, ReleaseChannel, TaskPhase};
use crate::infrastructure::os_platform::current_os_label;
use crate::presentation::views::modals::{IntegrityDialog, UnsignedPrompt};
use crate::presentation::views::settings::SettingsDraft;
use crate::presentation::views::{downloads, library, modals, settings, updates};
use crate::presentation::{theme, widgets};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Library,
    Downloads,
    Updates,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Overview,
    ReleaseNotes,
    Versions,
    Docs,
}

#[derive(Debug, Clone)]
pub struct TransferState {
    pub slug: String,
    pub tag: String,
    pub phase: TaskPhase,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub bytes_per_sec: f64,
}

#[derive(Debug, Clone)]
pub struct FinishedTransfer {
    pub slug: String,
    pub tag: String,
    pub ok: bool,
}

pub struct CosmicLauncherApp {
    cmd_tx: mpsc::UnboundedSender<AppCommand>,
    event_rx: mpsc::UnboundedReceiver<AppEvent>,

    base_dir_label: String,
    is_portable: bool,

    catalog: Vec<AppEntry>,
    installed: Vec<InstalledApp>,
    local_versions: HashMap<String, Vec<String>>,
    running_pids: HashMap<String, u32>,
    active_transfers: HashMap<String, TransferState>,
    finished_transfers: Vec<FinishedTransfer>,
    icon_textures: HashMap<String, TextureHandle>,
    app_logo_texture: Option<TextureHandle>,

    console_logs: Vec<ConsoleEntry>,
    console_expanded: bool,

    hub_status_label: String,
    hub_online: bool,
    disk_free: Option<u64>,

    selected_slug: Option<String>,
    active_view: ActiveView,
    detail_tab: DetailTab,

    settings_draft: SettingsDraft,

    show_app_modal: bool,
    confirm_uninstall: bool,
    unsigned_prompt: Option<UnsignedPrompt>,
    integrity_dialog: Option<IntegrityDialog>,
    show_quick_switcher: bool,
    quick_query: String,
    quick_idx: usize,
}

impl CosmicLauncherApp {
    pub fn new(
        ctx: &egui::Context,
        cmd_tx: mpsc::UnboundedSender<AppCommand>,
        event_rx: mpsc::UnboundedReceiver<AppEvent>,
        base_dir_label: String,
        is_portable: bool,
        initial_settings: LauncherSettings,
    ) -> Self {
        let app_logo_texture = load_texture_from_png_bytes(
            ctx,
            "cosmiclauncher_logo",
            include_bytes!("../../assets/cosmiclauncher.png"),
        );

        Self {
            cmd_tx,
            event_rx,
            base_dir_label,
            is_portable,
            catalog: Vec::new(),
            installed: Vec::new(),
            local_versions: HashMap::new(),
            running_pids: HashMap::new(),
            active_transfers: HashMap::new(),
            finished_transfers: Vec::new(),
            icon_textures: HashMap::new(),
            app_logo_texture,
            console_logs: Vec::new(),
            console_expanded: false,
            hub_status_label: "SYNCING...".to_string(),
            hub_online: true,
            disk_free: None,
            selected_slug: None,
            active_view: ActiveView::Library,
            detail_tab: DetailTab::Overview,
            settings_draft: SettingsDraft {
                hub_base_url: initial_settings.hub_base_url,
                auto_check_minutes: initial_settings.auto_check_minutes.to_string(),
                github_fallback: initial_settings.github_fallback,
                prelaunch_verify: initial_settings.prelaunch_verify,
                create_shortcuts: initial_settings.create_shortcuts,
                portable_enabled: is_portable,
            },
            show_app_modal: false,
            confirm_uninstall: false,
            unsigned_prompt: None,
            integrity_dialog: None,
            show_quick_switcher: false,
            quick_query: String::new(),
            quick_idx: 0,
        }
    }

    fn send_cmd(&self, cmd: AppCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.event_rx.try_recv() {
            match ev {
                AppEvent::CatalogUpdated {
                    apps,
                    from_cache,
                    offline,
                } => {
                    self.hub_online = !offline;
                    self.hub_status_label = if offline {
                        "OFFLINE (cached)".to_string()
                    } else if from_cache {
                        "ONLINE (cached)".to_string()
                    } else {
                        "ONLINE".to_string()
                    };
                    let library_apps = filter_library_apps(&apps);
                    if self.selected_slug.is_none()
                        || self.selected_slug.as_deref() == Some("cosmiclauncher")
                    {
                        self.selected_slug = library_apps
                            .iter()
                            .find(|a| a.slug == "febre")
                            .or_else(|| library_apps.first())
                            .map(|a| a.slug.clone());
                    }
                    self.catalog = apps;
                }
                AppEvent::InstalledUpdated { installed } => {
                    self.installed = installed;
                }
                AppEvent::SettingsLoaded(s) => {
                    self.settings_draft.hub_base_url = s.hub_base_url;
                    self.settings_draft.auto_check_minutes = s.auto_check_minutes.to_string();
                    self.settings_draft.github_fallback = s.github_fallback;
                    self.settings_draft.prelaunch_verify = s.prelaunch_verify;
                    self.settings_draft.create_shortcuts = s.create_shortcuts;
                }
                AppEvent::LocalVersionsLoaded { slug, versions } => {
                    self.local_versions.insert(slug, versions);
                }
                AppEvent::DiskFreeUpdated(bytes) => {
                    self.disk_free = bytes;
                }
                AppEvent::IconCached { slug, path } => {
                    if let std::collections::hash_map::Entry::Vacant(e) =
                        self.icon_textures.entry(slug)
                    {
                        if let Some(tex) = load_texture_from_path(ctx, e.key(), &path) {
                            e.insert(tex);
                        }
                    }
                }
                AppEvent::DownloadProgress {
                    slug,
                    tag,
                    phase,
                    downloaded,
                    total,
                    bytes_per_sec,
                } => {
                    self.active_transfers.insert(
                        slug.clone(),
                        TransferState {
                            slug,
                            tag,
                            phase,
                            downloaded,
                            total,
                            bytes_per_sec,
                        },
                    );
                }
                AppEvent::DownloadFinished { slug, tag, ok } => {
                    self.active_transfers.remove(&slug);
                    self.finished_transfers
                        .push(FinishedTransfer { slug, tag, ok });
                    if self.finished_transfers.len() > 30 {
                        self.finished_transfers.remove(0);
                    }
                }
                AppEvent::NeedsUnsignedConfirm {
                    slug,
                    tag,
                    filename,
                } => {
                    self.unsigned_prompt = Some(UnsignedPrompt {
                        slug,
                        tag,
                        filename,
                    });
                }
                AppEvent::VerifyResult {
                    slug,
                    ok,
                    filename,
                    expected,
                    actual,
                } => {
                    self.integrity_dialog = Some(IntegrityDialog {
                        slug,
                        ok,
                        filename,
                        expected,
                        actual,
                    });
                }
                AppEvent::ProcessStateChanged { slug, pid } => {
                    if let Some(p) = pid {
                        self.running_pids.insert(slug, p);
                    } else {
                        self.running_pids.remove(&slug);
                    }
                }
                AppEvent::SelfUpdateReadyToRestart => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                AppEvent::ConsoleLog { level, msg } => {
                    let timestamp = Local::now().format("%H:%M:%S").to_string();
                    self.console_logs.push(ConsoleEntry {
                        timestamp,
                        level,
                        msg,
                    });
                    if self.console_logs.len() > 300 {
                        self.console_logs.remove(0);
                    }
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (cmd_k, cmd_u, cmd_enter, cmd_comma, cmd_l, esc) = ctx.input(|i| {
            let m = i.modifiers.command || i.modifiers.ctrl;
            (
                m && i.key_pressed(egui::Key::K),
                m && i.key_pressed(egui::Key::U),
                m && i.key_pressed(egui::Key::Enter),
                m && i.key_pressed(egui::Key::Comma),
                m && i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::Escape),
            )
        });

        if cmd_k {
            self.show_quick_switcher = !self.show_quick_switcher;
            self.quick_query.clear();
            self.quick_idx = 0;
        }
        if cmd_u {
            self.send_cmd(AppCommand::SyncCatalog {
                force_github_fallback: false,
            });
        }
        if cmd_comma {
            self.active_view = ActiveView::Settings;
        }
        if cmd_l {
            self.console_expanded = !self.console_expanded;
        }
        if cmd_enter {
            if let Some(slug) = self.selected_slug.clone() {
                if slug != "cosmiclauncher" {
                    if self.installed.iter().any(|i| i.slug == slug) {
                        self.send_cmd(AppCommand::Launch { slug });
                    } else if let Some(app) = self.catalog.iter().find(|a| a.slug == slug) {
                        if let Some(rel) = &app.latest_release {
                            self.send_cmd(AppCommand::InstallOrUpdate {
                                slug,
                                tag: rel.tag.clone(),
                                allow_missing_digest: false,
                            });
                        }
                    }
                }
            }
        }
        if esc {
            self.show_quick_switcher = false;
            self.show_app_modal = false;
            self.confirm_uninstall = false;
            self.unsigned_prompt = None;
            self.integrity_dialog = None;
        }
    }
}

impl eframe::App for CosmicLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);
        self.handle_shortcuts(ctx);

        let cmd_tx = self.cmd_tx.clone();
        let send_cmd = move |cmd: AppCommand| {
            let _ = cmd_tx.send(cmd);
        };

        let self_update_tag = self
            .catalog
            .iter()
            .find(|a| a.slug == "cosmiclauncher")
            .and_then(|a| a.latest_release.as_ref())
            .filter(|r| {
                is_newer_version(
                    concat!("v", env!("CARGO_PKG_VERSION")),
                    &r.tag,
                    ReleaseChannel::Stable,
                )
            })
            .map(|r| r.tag.clone());

        // Top Bar
        egui::TopBottomPanel::top("top_bar")
            .exact_height(42.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_ELEVATED)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(tex) = &self.app_logo_texture {
                        ui.image((tex.id(), Vec2::splat(20.0)));
                    }
                    ui.label(
                        RichText::new("COSMICLAUNCHER")
                            .size(13.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    widgets::chip(ui, &format!("v{}", env!("CARGO_PKG_VERSION")));
                    if self.is_portable {
                        widgets::badge(ui, "PORTABLE", theme::WARN);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(current_os_label())
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.separator();
                        if widgets::outline_button(ui, "CHECK UPDATES", true).clicked() {
                            send_cmd(AppCommand::SyncCatalog {
                                force_github_fallback: false,
                            });
                        }
                        if let Some(tag) = &self_update_tag {
                            if widgets::primary_button(ui, "UPDATE LAUNCHER", true).clicked() {
                                send_cmd(AppCommand::InstallOrUpdate {
                                    slug: "cosmiclauncher".to_string(),
                                    tag: tag.clone(),
                                    allow_missing_digest: false,
                                });
                            }
                        }
                    });
                });
            });

        // Bottom Console
        let console_h = if self.console_expanded { 210.0 } else { 96.0 };
        egui::TopBottomPanel::bottom("console_panel")
            .exact_height(console_h)
            .frame(
                Frame::new()
                    .fill(theme::BG_ELEVATED)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ACTIVITY CONSOLE")
                            .size(10.0)
                            .strong()
                            .color(theme::TEXT_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let toggle_lbl = if self.console_expanded {
                            "COLLAPSE"
                        } else {
                            "EXPAND"
                        };
                        if ui
                            .small_button(
                                RichText::new(toggle_lbl)
                                    .size(10.0)
                                    .color(theme::TEXT_SECONDARY),
                            )
                            .clicked()
                        {
                            self.console_expanded = !self.console_expanded;
                        }
                    });
                });
                ui.add_space(4.0);
                widgets::console_pane(ui, &self.console_logs, console_h - 38.0);
            });

        // Left Sidebar
        let library_apps = filter_library_apps(&self.catalog);
        let update_count = updates::compute_updates(&self.catalog, &self.installed).len();
        egui::SidePanel::left("sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .inner_margin(Margin::symmetric(10, 12)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("LIBRARY ({})", library_apps.len()))
                        .size(10.0)
                        .strong()
                        .color(theme::TEXT_MUTED),
                );
                ui.add_space(6.0);

                for app in &library_apps {
                    let is_sel = self.active_view == ActiveView::Library
                        && self.selected_slug.as_deref() == Some(app.slug.as_str());
                    let inst = self.installed.iter().find(|i| i.slug == app.slug);
                    let dot_color = if inst.is_some() {
                        theme::OK
                    } else if app.status == AppStatus::Available {
                        theme::ACCENT
                    } else {
                        theme::WARN
                    };
                    let sub_label = inst
                        .map(|i| i.tag.as_str())
                        .or_else(|| app.latest_release.as_ref().map(|r| r.tag.as_str()))
                        .unwrap_or("Coming Soon");

                    let resp = Frame::new()
                        .fill(if is_sel {
                            theme::BG_ELEVATED
                        } else {
                            theme::BG_SIDEBAR
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if is_sel {
                                theme::BORDER_ACCENT
                            } else {
                                egui::Color32::TRANSPARENT
                            },
                        ))
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::symmetric(8, 7))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if let Some(tex) = self.icon_textures.get(&app.slug) {
                                    ui.image((tex.id(), Vec2::splat(24.0)));
                                } else {
                                    widgets::app_monogram(ui, &app.name, 24.0);
                                }
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(RichText::new(&app.name).size(12.0).strong().color(
                                        if is_sel {
                                            theme::TEXT
                                        } else {
                                            theme::TEXT_SECONDARY
                                        },
                                    ));
                                    ui.label(
                                        RichText::new(sub_label)
                                            .size(10.0)
                                            .color(theme::TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::ZERO,
                                            dot_color,
                                        );
                                    },
                                );
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        self.selected_slug = Some(app.slug.clone());
                        self.active_view = ActiveView::Library;
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                for (view, label) in [
                    (
                        ActiveView::Downloads,
                        format!("DOWNLOADS ({})", self.active_transfers.len()),
                    ),
                    (ActiveView::Updates, format!("UPDATES ({update_count})")),
                    (ActiveView::Settings, "SETTINGS".to_string()),
                ] {
                    let active = self.active_view == view;
                    let btn = egui::Button::new(RichText::new(label).size(11.5).color(if active {
                        theme::ACCENT
                    } else {
                        theme::TEXT_SECONDARY
                    }))
                    .fill(if active {
                        theme::BG_ELEVATED
                    } else {
                        theme::BG_SIDEBAR
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active {
                            theme::BORDER_ACCENT
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    ))
                    .corner_radius(CornerRadius::ZERO)
                    .min_size(Vec2::new(ui.available_width(), 28.0));
                    if ui.add(btn).clicked() {
                        self.active_view = view;
                    }
                    ui.add_space(3.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let disk_text = self
                        .disk_free
                        .map(|b| format!("Disk Free: {}", widgets::format_bytes(b)))
                        .unwrap_or_else(|| "Disk Free: —".to_string());
                    ui.label(RichText::new(disk_text).size(10.5).color(theme::TEXT_MUTED));
                    ui.label(
                        RichText::new(format!("Hub: {}", self.hub_status_label))
                            .size(10.5)
                            .color(if self.hub_online {
                                theme::OK
                            } else {
                                theme::WARN
                            }),
                    );
                    ui.separator();
                });
            });

        // Main Content Area
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(18, 16)),
            )
            .show(ctx, |ui| match self.active_view {
                ActiveView::Library => {
                    let maybe_app = self
                        .selected_slug
                        .as_deref()
                        .filter(|s| *s != "cosmiclauncher")
                        .and_then(|s| self.catalog.iter().find(|a| a.slug == s));
                    if let Some(app) = maybe_app {
                        let installed = self.installed.iter().find(|i| i.slug == app.slug);
                        let pid = self.running_pids.get(&app.slug).copied();
                        let transfer = self.active_transfers.get(&app.slug);
                        let tex = self.icon_textures.get(&app.slug);
                        library::show(
                            ui,
                            app,
                            installed,
                            pid,
                            transfer,
                            tex,
                            &mut self.detail_tab,
                            &mut self.show_app_modal,
                            &send_cmd,
                        );
                    } else {
                        ui.label(
                            RichText::new(
                                "Select an app from the sidebar or sync catalog from the Web Hub.",
                            )
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                        );
                    }
                }
                ActiveView::Downloads => {
                    downloads::show(
                        ui,
                        &self.active_transfers,
                        &self.finished_transfers,
                        &send_cmd,
                    );
                }
                ActiveView::Updates => {
                    updates::show(ui, &self.catalog, &self.installed, &send_cmd);
                }
                ActiveView::Settings => {
                    settings::show(
                        ui,
                        &self.base_dir_label,
                        self.is_portable,
                        &mut self.settings_draft,
                        &send_cmd,
                    );
                }
            });

        // Modals
        if let Some(prompt) = self.unsigned_prompt.clone() {
            let mut close = false;
            modals::show_unsigned_modal(ctx, &prompt, &mut close, &send_cmd);
            if close {
                self.unsigned_prompt = None;
            }
        }

        if let Some(dialog) = self.integrity_dialog.clone() {
            let mut close = false;
            modals::show_integrity_modal(ctx, &dialog, &mut close);
            if close {
                self.integrity_dialog = None;
            }
        }

        if self.show_app_modal {
            if let Some(slug) = self.selected_slug.clone() {
                if let (Some(app), Some(inst)) = (
                    self.catalog.iter().find(|a| a.slug == slug),
                    self.installed.iter().find(|i| i.slug == slug),
                ) {
                    let versions = self.local_versions.get(&slug).cloned().unwrap_or_default();
                    let mut close = false;
                    modals::show_app_settings_modal(
                        ctx,
                        app,
                        inst,
                        &versions,
                        &mut self.confirm_uninstall,
                        &mut close,
                        &send_cmd,
                    );
                    if close {
                        self.show_app_modal = false;
                    }
                } else {
                    self.show_app_modal = false;
                }
            }
        }

        if self.show_quick_switcher {
            let mut close = false;
            let mut picked = None;
            let quick_apps: Vec<AppEntry> = filter_library_apps(&self.catalog)
                .into_iter()
                .cloned()
                .collect();
            modals::show_quick_switcher(
                ctx,
                &quick_apps,
                &mut self.quick_query,
                &mut self.quick_idx,
                &mut picked,
                &mut close,
            );
            if let Some(slug) = picked {
                self.selected_slug = Some(slug);
                self.active_view = ActiveView::Library;
            }
            if close {
                self.show_quick_switcher = false;
            }
        }
    }
}

fn load_texture_from_png_bytes(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let pixels = img.into_raw();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
    Some(ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR))
}

fn load_texture_from_path(ctx: &egui::Context, slug: &str, path: &Path) -> Option<TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    load_texture_from_png_bytes(ctx, &format!("icon_{slug}"), &bytes)
}
