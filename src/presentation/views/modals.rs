use egui::{CornerRadius, Frame, Margin, RichText, Stroke};

use crate::application::events::AppCommand;
use crate::domain::entities::{AppEntry, InstalledApp};
use crate::domain::enums::ReleaseChannel;
use crate::presentation::{theme, widgets};

#[derive(Debug, Clone)]
pub struct UnsignedPrompt {
    pub slug: String,
    pub tag: String,
    pub filename: String,
}

#[derive(Debug, Clone)]
pub struct IntegrityDialog {
    pub slug: String,
    pub ok: bool,
    pub filename: String,
    pub expected: String,
    pub actual: String,
}

pub fn show_unsigned_modal(
    ctx: &egui::Context,
    prompt: &UnsignedPrompt,
    close: &mut bool,
    send_cmd: &dyn Fn(AppCommand),
) {
    egui::Window::new("UNSIGNED ARTIFACT CONFIRMATION")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(theme::BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, theme::WARN))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(18, 14)),
        )
        .show(ctx, |ui| {
            ui.set_width(460.0);
            widgets::badge(ui, "MISSING SHA-256 DIGEST", theme::WARN);
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "{} ({}) does not publish a SHA-256 checksum.",
                    prompt.filename, prompt.tag
                ))
                .size(12.5)
                .color(theme::TEXT),
            );
            ui.label(
                RichText::new("Only proceed if you trust the release source.")
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, "INSTALL ANYWAY", true).clicked() {
                    send_cmd(AppCommand::InstallOrUpdate {
                        slug: prompt.slug.clone(),
                        tag: prompt.tag.clone(),
                        allow_missing_digest: true,
                    });
                    *close = true;
                }
                if widgets::outline_button(ui, "CANCEL", true).clicked() {
                    *close = true;
                }
            });
        });
}

pub fn show_integrity_modal(ctx: &egui::Context, dialog: &IntegrityDialog, close: &mut bool) {
    let accent = if dialog.ok { theme::OK } else { theme::DANGER };
    egui::Window::new("INTEGRITY VERIFICATION")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(theme::BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, accent))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(18, 14)),
        )
        .show(ctx, |ui| {
            ui.set_width(540.0);
            widgets::badge(
                ui,
                if dialog.ok {
                    "SHA-256 MATCH"
                } else {
                    "SHA-256 MISMATCH"
                },
                accent,
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(&dialog.filename)
                    .size(12.5)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.add_space(8.0);

            ui.label(
                RichText::new("EXPECTED SHA-256")
                    .size(10.0)
                    .color(theme::TEXT_MUTED),
            );
            Frame::new()
                .fill(theme::BG_INSET)
                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(if dialog.expected.is_empty() {
                            "(none recorded)"
                        } else {
                            &dialog.expected
                        })
                        .size(11.0)
                        .color(theme::TEXT_SECONDARY),
                    );
                });

            ui.add_space(6.0);
            ui.label(
                RichText::new("ACTUAL SHA-256")
                    .size(10.0)
                    .color(theme::TEXT_MUTED),
            );
            Frame::new()
                .fill(theme::BG_INSET)
                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(&dialog.actual).size(11.0).color(accent));
                });

            ui.add_space(12.0);
            if widgets::outline_button(ui, "CLOSE", true).clicked() {
                *close = true;
            }
        });
}

#[allow(clippy::too_many_arguments)]
pub fn show_app_settings_modal(
    ctx: &egui::Context,
    app: &AppEntry,
    installed: &InstalledApp,
    local_versions: &[String],
    confirm_uninstall: &mut bool,
    close: &mut bool,
    send_cmd: &dyn Fn(AppCommand),
) {
    let mut channel = ReleaseChannel::from_str_lossy(&installed.channel);
    let mut auto_update = installed.auto_update;
    let mut config_changed = false;

    egui::Window::new(format!(
        "{} — SETTINGS & ROLLBACK",
        app.name.to_ascii_uppercase()
    ))
    .collapsible(false)
    .resizable(false)
    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    .frame(
        Frame::new()
            .fill(theme::BG_ELEVATED)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_ACCENT))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(18, 14)),
    )
    .show(ctx, |ui| {
        ui.set_width(460.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Release Channel:")
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            );
            for ch in [ReleaseChannel::Stable, ReleaseChannel::Beta] {
                if ui.selectable_label(channel == ch, ch.label()).clicked() && channel != ch {
                    channel = ch;
                    config_changed = true;
                }
            }
        });

        if ui
            .checkbox(&mut auto_update, "Enable auto-update for this app")
            .changed()
        {
            config_changed = true;
        }

        if config_changed {
            send_cmd(AppCommand::UpdateAppConfig {
                slug: app.slug.clone(),
                channel,
                auto_update,
            });
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            RichText::new("LOCAL VERSIONS (ROLLBACK)")
                .size(10.5)
                .strong()
                .color(theme::ACCENT),
        );
        ui.add_space(4.0);

        if local_versions.is_empty() {
            ui.label(
                RichText::new("No cached local versions.")
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
            );
        } else {
            for ver in local_versions {
                let is_active = ver == &installed.tag;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ver).size(12.0).color(if is_active {
                        theme::OK
                    } else {
                        theme::TEXT
                    }));
                    if is_active {
                        widgets::badge(ui, "ACTIVE", theme::OK);
                    } else if widgets::outline_button(ui, "ROLLBACK", true).clicked() {
                        send_cmd(AppCommand::Rollback {
                            slug: app.slug.clone(),
                            target_tag: ver.clone(),
                        });
                        *close = true;
                    }
                });
            }
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if widgets::outline_button(ui, "OPEN FOLDER", true).clicked() {
                send_cmd(AppCommand::OpenFolder {
                    slug: app.slug.clone(),
                });
            }
            if *confirm_uninstall {
                if widgets::danger_button(ui, "CONFIRM UNINSTALL", true).clicked() {
                    send_cmd(AppCommand::Uninstall {
                        slug: app.slug.clone(),
                    });
                    *confirm_uninstall = false;
                    *close = true;
                }
                if widgets::outline_button(ui, "CANCEL", true).clicked() {
                    *confirm_uninstall = false;
                }
            } else if widgets::danger_button(ui, "UNINSTALL", true).clicked() {
                *confirm_uninstall = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::outline_button(ui, "CLOSE", true).clicked() {
                    *confirm_uninstall = false;
                    *close = true;
                }
            });
        });
    });
}

pub fn show_quick_switcher(
    ctx: &egui::Context,
    catalog: &[AppEntry],
    query: &mut String,
    selected_idx: &mut usize,
    picked_slug: &mut Option<String>,
    close: &mut bool,
) {
    let matches: Vec<&AppEntry> = catalog
        .iter()
        .filter(|a| fuzzy_match(&a.name, query) || fuzzy_match(&a.slug, query))
        .collect();

    if !matches.is_empty() {
        *selected_idx = (*selected_idx).min(matches.len() - 1);
    } else {
        *selected_idx = 0;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !matches.is_empty() {
        *selected_idx = (*selected_idx + 1) % matches.len();
    }
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !matches.is_empty() {
        *selected_idx = if *selected_idx == 0 {
            matches.len() - 1
        } else {
            *selected_idx - 1
        };
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        if let Some(app) = matches.get(*selected_idx) {
            *picked_slug = Some(app.slug.clone());
            *close = true;
        }
    }

    egui::Window::new("QUICK SWITCHER (Ctrl+K)")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 90.0))
        .frame(
            Frame::new()
                .fill(theme::BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_ACCENT))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(14, 12)),
        )
        .show(ctx, |ui| {
            ui.set_width(420.0);
            let input = ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text("Type app name...")
                    .desired_width(f32::INFINITY),
            );
            input.request_focus();
            ui.add_space(8.0);

            if matches.is_empty() {
                ui.label(
                    RichText::new("No matching apps.")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                for (idx, app) in matches.iter().enumerate() {
                    let active = idx == *selected_idx;
                    let btn = egui::Button::new(
                        RichText::new(format!("{}  —  {}", app.name, app.status.label()))
                            .size(12.0)
                            .color(if active { theme::ACCENT } else { theme::TEXT }),
                    )
                    .fill(if active {
                        theme::BG_INSET
                    } else {
                        theme::BG_ELEVATED
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active {
                            theme::BORDER_ACCENT
                        } else {
                            theme::BORDER
                        },
                    ))
                    .corner_radius(CornerRadius::ZERO)
                    .min_size(egui::vec2(ui.available_width(), 28.0));
                    if ui.add(btn).clicked() {
                        *picked_slug = Some(app.slug.clone());
                        *close = true;
                    }
                }
            }
        });
}

fn fuzzy_match(haystack: &str, needle: &str) -> bool {
    let q = needle.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let h = haystack.to_ascii_lowercase();
    let mut chars = q.chars();
    let Some(mut target) = chars.next() else {
        return true;
    };
    for c in h.chars() {
        if c == target {
            if let Some(next) = chars.next() {
                target = next;
            } else {
                return true;
            }
        }
    }
    false
}
