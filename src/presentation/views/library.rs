use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Vec2};

use crate::application::events::AppCommand;
use crate::application::update_service::{
    is_newer_version, pick_latest_release_for_channel, select_artifact_for_platform,
};
use crate::domain::entities::{AppEntry, InstalledApp};
use crate::domain::enums::{AppStatus, ReleaseChannel};
use crate::infrastructure::os_platform::{current_arch, current_os_platform};
use crate::presentation::app::{DetailTab, TransferState};
use crate::presentation::{theme, widgets};

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    app: &AppEntry,
    installed: Option<&InstalledApp>,
    running_pid: Option<u32>,
    active_transfer: Option<&TransferState>,
    icon_texture: Option<&egui::TextureHandle>,
    detail_tab: &mut DetailTab,
    on_open_app_modal: &mut bool,
    send_cmd: &dyn Fn(AppCommand),
) {
    let channel = installed
        .map(|i| ReleaseChannel::from_str_lossy(&i.channel))
        .unwrap_or(ReleaseChannel::Stable);
    let latest_rel = pick_latest_release_for_channel(app, channel);
    let latest_art = latest_rel.and_then(|r| {
        select_artifact_for_platform(&r.artifacts, current_os_platform(), current_arch())
    });

    let has_update = match (installed, latest_rel) {
        (Some(inst), Some(rel)) => is_newer_version(&inst.tag, &rel.tag, channel),
        _ => false,
    };

    // Header
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        if let Some(tex) = icon_texture {
            ui.image((tex.id(), Vec2::splat(48.0)));
        } else {
            widgets::app_monogram(ui, &app.name, 48.0);
        }

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&app.name)
                        .size(20.0)
                        .strong()
                        .color(theme::TEXT),
                );
                widgets::badge(ui, app.status.label(), widgets::status_color(app.status));
                if let Some(inst) = installed {
                    widgets::chip(ui, &inst.tag);
                    widgets::chip(ui, &format!("CHANNEL: {}", channel.label()));
                } else if let Some(rel) = latest_rel {
                    widgets::chip(ui, &rel.tag);
                }
                if has_update {
                    widgets::badge(ui, "UPDATE READY", theme::WARN);
                }
                if let Some(pid) = running_pid {
                    widgets::badge(ui, &format!("RUNNING ({pid})"), theme::OK);
                }
            });
            ui.label(
                RichText::new(&app.tagline)
                    .size(12.5)
                    .color(theme::TEXT_SECONDARY),
            );
        });
    });

    ui.add_space(12.0);

    // 3-column Metadata Grid
    let col_w = ((ui.available_width() - 16.0) / 3.0).max(120.0);
    let platforms_str = if app.platforms.is_empty() {
        "Win 10/11, macOS".to_string()
    } else {
        app.platforms
            .iter()
            .map(|p| p.label())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let (integrity_text, integrity_color) = if let Some(inst) = installed {
        if !inst.installed_sha256.is_empty() {
            let short = &inst.installed_sha256[..inst.installed_sha256.len().min(12)];
            (format!("SHA-256 {short}…"), theme::OK)
        } else {
            ("INSTALLED (NO HASH)".to_string(), theme::WARN)
        }
    } else if let Some(art) = latest_art {
        if !art.sha256.is_empty() {
            let short = &art.sha256[..art.sha256.len().min(12)];
            (format!("SHA-256 {short}…"), theme::ACCENT)
        } else {
            ("UNSIGNED ARTIFACT".to_string(), theme::WARN)
        }
    } else {
        ("Verified on release".to_string(), theme::TEXT_MUTED)
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::meta_cell(
            ui,
            "RUNTIME",
            if app.tech_stack.is_empty() {
                "100% Rust"
            } else {
                &app.tech_stack
            },
            theme::TEXT,
            col_w,
        );
        widgets::meta_cell(ui, "PLATFORMS", &platforms_str, theme::TEXT, col_w);
        widgets::meta_cell(ui, "INTEGRITY", &integrity_text, integrity_color, col_w);
    });

    ui.add_space(12.0);

    // Action Bar
    if let Some(transfer) = active_transfer {
        let frac = transfer
            .total
            .filter(|t| *t > 0)
            .map(|t| transfer.downloaded as f32 / t as f32)
            .unwrap_or(0.0);
        let status_label = match transfer.phase {
            crate::domain::enums::TaskPhase::Downloading => format!(
                "{} {}% ({})",
                transfer.phase.label(),
                (frac * 100.0) as u32,
                widgets::format_speed(transfer.bytes_per_sec)
            ),
            other => other.label().to_string(),
        };
        ui.horizontal(|ui| {
            ui.allocate_ui(
                Vec2::new((ui.available_width() - 96.0).max(160.0), 30.0),
                |ui| {
                    widgets::sharp_progress_bar(ui, frac, 30.0, Some(&status_label));
                },
            );
            if widgets::danger_button(ui, "CANCEL", true).clicked() {
                send_cmd(AppCommand::CancelDownload {
                    slug: app.slug.clone(),
                });
            }
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(inst) = installed {
                let launch_label = if running_pid.is_some() {
                    format!("RUNNING {}", app.name.to_ascii_uppercase())
                } else {
                    format!("LAUNCH {}", app.name.to_ascii_uppercase())
                };
                if widgets::primary_button(ui, &launch_label, running_pid.is_none()).clicked() {
                    send_cmd(AppCommand::Launch {
                        slug: app.slug.clone(),
                    });
                }
                if widgets::outline_button(ui, "VERIFY SHA-256", true).clicked() {
                    send_cmd(AppCommand::VerifyInstalled {
                        slug: app.slug.clone(),
                    });
                }
                if has_update {
                    if let Some(rel) = latest_rel {
                        if widgets::primary_button(
                            ui,
                            &format!("UPDATE {}", rel.tag),
                            running_pid.is_none(),
                        )
                        .clicked()
                        {
                            send_cmd(AppCommand::InstallOrUpdate {
                                slug: app.slug.clone(),
                                tag: rel.tag.clone(),
                                allow_missing_digest: false,
                            });
                        }
                    }
                }
                if widgets::outline_button(ui, "...", true).clicked() {
                    send_cmd(AppCommand::LoadLocalVersions {
                        slug: app.slug.clone(),
                    });
                    *on_open_app_modal = true;
                }
                ui.label(
                    RichText::new(format!("Installed {}", inst.tag))
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                );
            } else if app.status == AppStatus::ComingSoon && latest_rel.is_none() {
                widgets::outline_button(ui, "COMING SOON", false);
                if !app.github_repo.is_empty()
                    && widgets::outline_button(ui, "OPEN GITHUB", true).clicked()
                {
                    send_cmd(AppCommand::OpenUrl {
                        url: format!("https://github.com/{}", app.github_repo),
                    });
                }
            } else if let Some(rel) = latest_rel {
                let install_enabled = latest_art.is_some();
                let label = format!("INSTALL {} {}", app.name.to_ascii_uppercase(), rel.tag);
                if widgets::primary_button(ui, &label, install_enabled).clicked() {
                    send_cmd(AppCommand::InstallOrUpdate {
                        slug: app.slug.clone(),
                        tag: rel.tag.clone(),
                        allow_missing_digest: false,
                    });
                }
                if let Some(art) = latest_art {
                    ui.label(
                        RichText::new(format!("{} · {}", art.filename, art.size_label))
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                } else {
                    ui.label(
                        RichText::new("No artifact for this OS yet.")
                            .size(11.0)
                            .color(theme::WARN),
                    );
                }
            } else {
                widgets::outline_button(ui, "NO RELEASES PUBLISHED", false);
            }
        });
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);

    // Detail Tabs
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (tab, label) in [
            (DetailTab::Overview, "Overview"),
            (DetailTab::ReleaseNotes, "Release Notes"),
            (DetailTab::Versions, "Versions"),
            (DetailTab::Docs, "Docs"),
        ] {
            let active = *detail_tab == tab;
            let btn = egui::Button::new(RichText::new(label).size(11.5).color(if active {
                theme::ACCENT
            } else {
                theme::TEXT_SECONDARY
            }))
            .fill(if active { theme::BG_INSET } else { theme::BG })
            .stroke(Stroke::new(
                1.0_f32,
                if active {
                    theme::BORDER_ACCENT
                } else {
                    theme::BORDER
                },
            ))
            .corner_radius(CornerRadius::ZERO);
            if ui.add(btn).clicked() {
                *detail_tab = tab;
            }
        }
    });

    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt(("library_detail_scroll", &app.slug, *detail_tab as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| match *detail_tab {
            DetailTab::Overview => render_overview(ui, app),
            DetailTab::ReleaseNotes => render_release_notes(ui, latest_rel),
            DetailTab::Versions => {
                render_versions(ui, app, installed, running_pid.is_some(), send_cmd)
            }
            DetailTab::Docs => render_docs(ui, app),
        });
}

fn render_overview(ui: &mut egui::Ui, app: &AppEntry) {
    if !app.description.is_empty() {
        ui.label(
            RichText::new(&app.description)
                .size(12.5)
                .color(theme::TEXT_SECONDARY),
        );
        ui.add_space(10.0);
    }

    if app.features.is_empty() {
        ui.label(
            RichText::new("Feature highlights will appear once published in the Web Hub catalog.")
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
        return;
    }

    for feat in &app.features {
        Frame::new()
            .fill(theme::BG_ELEVATED)
            .stroke(Stroke::new(1.0_f32, theme::BORDER))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(&feat.title)
                        .size(12.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(&feat.description)
                        .size(11.5)
                        .color(theme::TEXT_SECONDARY),
                );
            });
        ui.add_space(6.0);
    }
}

fn render_release_notes(ui: &mut egui::Ui, rel: Option<&crate::domain::entities::ReleaseEntry>) {
    let Some(rel) = rel else {
        ui.label(
            RichText::new("No release notes available yet.")
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
        return;
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&rel.tag)
                .size(14.0)
                .strong()
                .color(theme::ACCENT),
        );
        ui.label(RichText::new(&rel.title).size(13.0).color(theme::TEXT));
    });
    ui.label(
        RichText::new(format!(
            "Published: {}",
            &rel.published_at[..rel.published_at.len().min(10)]
        ))
        .size(11.0)
        .color(theme::TEXT_MUTED),
    );
    ui.add_space(8.0);
    if rel.notes.trim().is_empty() {
        ui.label(RichText::new("No changelog notes provided.").color(theme::TEXT_MUTED));
    } else {
        for line in rel.notes.lines() {
            ui.label(RichText::new(line).size(12.0).color(theme::TEXT_SECONDARY));
        }
    }
}

fn render_versions(
    ui: &mut egui::Ui,
    app: &AppEntry,
    installed: Option<&InstalledApp>,
    is_running: bool,
    send_cmd: &dyn Fn(AppCommand),
) {
    if app.releases.is_empty() {
        ui.label(
            RichText::new("No releases have been published for this app yet.")
                .size(12.0)
                .color(theme::TEXT_MUTED),
        );
        return;
    }

    for rel in &app.releases {
        let is_active = installed.map(|i| i.tag == rel.tag).unwrap_or(false);
        Frame::new()
            .fill(theme::BG_ELEVATED)
            .stroke(Stroke::new(
                1.0_f32,
                if is_active {
                    theme::BORDER_ACCENT
                } else {
                    theme::BORDER
                },
            ))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&rel.tag)
                            .size(13.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    if rel.is_latest {
                        widgets::badge(ui, "LATEST", theme::ACCENT);
                    }
                    if is_active {
                        widgets::badge(ui, "INSTALLED", theme::OK);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !is_active
                            && widgets::outline_button(ui, "INSTALL", !is_running).clicked()
                        {
                            send_cmd(AppCommand::InstallOrUpdate {
                                slug: app.slug.clone(),
                                tag: rel.tag.clone(),
                                allow_missing_digest: false,
                            });
                        }
                    });
                });
                ui.label(
                    RichText::new(&rel.title)
                        .size(11.5)
                        .color(theme::TEXT_SECONDARY),
                );
                if let Some(art) = select_artifact_for_platform(
                    &rel.artifacts,
                    current_os_platform(),
                    current_arch(),
                ) {
                    let sha_preview = if art.sha256.is_empty() {
                        "unsigned".to_string()
                    } else {
                        format!("sha256:{}…", &art.sha256[..art.sha256.len().min(16)])
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {}",
                            art.filename, art.size_label, sha_preview
                        ))
                        .size(10.5)
                        .color(theme::TEXT_MUTED),
                    );
                }
            });
        ui.add_space(6.0);
    }
}

fn render_docs(ui: &mut egui::Ui, app: &AppEntry) {
    let docs = &app.docs;
    if let Some(intro) = &docs.intro {
        ui.label(RichText::new(intro).size(12.0).color(theme::TEXT_SECONDARY));
        ui.add_space(8.0);
    }

    if !docs.shortcuts.is_empty() {
        ui.label(
            RichText::new("SHORTCUTS")
                .size(10.5)
                .strong()
                .color(theme::ACCENT),
        );
        for sc in &docs.shortcuts {
            ui.label(
                RichText::new(format!("• {sc}"))
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
        }
        ui.add_space(8.0);
    }

    if !docs.data_paths.is_empty() {
        ui.label(
            RichText::new("DATA PATHS")
                .size(10.5)
                .strong()
                .color(theme::ACCENT),
        );
        for dp in &docs.data_paths {
            ui.label(
                RichText::new(format!("• {dp}"))
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
        }
        ui.add_space(8.0);
    }

    if !docs.commands.is_empty() {
        ui.label(
            RichText::new("COMMANDS")
                .size(10.5)
                .strong()
                .color(theme::ACCENT),
        );
        for cmd in &docs.commands {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&cmd.cmd).size(11.5).color(theme::OK));
                ui.label(
                    RichText::new(&cmd.desc)
                        .size(11.5)
                        .color(theme::TEXT_SECONDARY),
                );
            });
        }
    }
}
