use egui::{CornerRadius, Frame, Margin, RichText, Stroke};

use crate::application::events::AppCommand;
use crate::presentation::{theme, widgets};

pub struct SettingsDraft {
    pub hub_base_url: String,
    pub auto_check_minutes: String,
    pub github_fallback: bool,
    pub prelaunch_verify: bool,
    pub create_shortcuts: bool,
    pub portable_enabled: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    base_dir_label: &str,
    is_portable: bool,
    draft: &mut SettingsDraft,
    send_cmd: &dyn Fn(AppCommand),
) {
    ui.label(
        RichText::new("LAUNCHER SETTINGS")
            .size(16.0)
            .strong()
            .color(theme::TEXT),
    );
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("settings_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .fill(theme::BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new("STORAGE").size(10.5).strong().color(theme::ACCENT));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Base Directory:").size(12.0).color(theme::TEXT_SECONDARY));
                        ui.label(RichText::new(base_dir_label).size(12.0).color(theme::TEXT));
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Mode:").size(12.0).color(theme::TEXT_SECONDARY));
                        widgets::badge(
                            ui,
                            if is_portable { "PORTABLE" } else { "INSTALLED" },
                            if is_portable { theme::WARN } else { theme::OK },
                        );
                    });
                    if ui
                        .checkbox(
                            &mut draft.portable_enabled,
                            "Portable mode (creates portable.flag beside executable; restart required)",
                        )
                        .changed()
                    {
                        send_cmd(AppCommand::TogglePortable {
                            enable: draft.portable_enabled,
                        });
                    }
                    ui.add_space(4.0);
                    if widgets::outline_button(ui, "OPEN DATA FOLDER", true).clicked() {
                        send_cmd(AppCommand::OpenFolder {
                            slug: String::new(),
                        });
                    }
                });

            ui.add_space(10.0);

            Frame::new()
                .fill(theme::BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new("CATALOG & UPDATES").size(10.5).strong().color(theme::ACCENT));
                    ui.add_space(4.0);

                    ui.label(RichText::new("Web Hub Base URL").size(11.5).color(theme::TEXT_SECONDARY));
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.hub_base_url)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(6.0);

                    ui.label(
                        RichText::new("Auto-check interval (minutes, 0 to disable)")
                            .size(11.5)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.auto_check_minutes)
                            .desired_width(120.0),
                    );
                    ui.add_space(6.0);

                    ui.checkbox(&mut draft.github_fallback, "Fallback directly to GitHub Releases");
                    ui.checkbox(&mut draft.prelaunch_verify, "Verify SHA-256 before every launch");
                    ui.checkbox(&mut draft.create_shortcuts, "Create Start Menu / Applications shortcuts on install");

                    ui.add_space(10.0);
                    if widgets::primary_button(ui, "SAVE SETTINGS", true).clicked() {
                        let url = draft.hub_base_url.trim().trim_end_matches('/').to_string();
                        if !url.is_empty() {
                            send_cmd(AppCommand::SaveSetting {
                                key: "hub_base_url".to_string(),
                                value: url,
                            });
                        }
                        let mins = draft
                            .auto_check_minutes
                            .trim()
                            .parse::<u64>()
                            .unwrap_or(60);
                        send_cmd(AppCommand::SaveSetting {
                            key: "auto_check_minutes".to_string(),
                            value: mins.to_string(),
                        });
                        send_cmd(AppCommand::SaveSetting {
                            key: "github_fallback".to_string(),
                            value: draft.github_fallback.to_string(),
                        });
                        send_cmd(AppCommand::SaveSetting {
                            key: "prelaunch_verify".to_string(),
                            value: draft.prelaunch_verify.to_string(),
                        });
                        send_cmd(AppCommand::SaveSetting {
                            key: "create_shortcuts".to_string(),
                            value: draft.create_shortcuts.to_string(),
                        });
                    }
                });
        });
}
