use egui::{CornerRadius, Frame, Margin, RichText, Stroke};

use crate::application::events::AppCommand;
use crate::application::update_service::{is_newer_version, pick_latest_release_for_channel};
use crate::domain::entities::{AppEntry, InstalledApp};
use crate::domain::enums::ReleaseChannel;
use crate::presentation::{theme, widgets};

pub fn compute_updates<'a>(
    catalog: &'a [AppEntry],
    installed: &'a [InstalledApp],
) -> Vec<(
    &'a AppEntry,
    &'a InstalledApp,
    &'a crate::domain::entities::ReleaseEntry,
)> {
    let mut list = Vec::new();
    for inst in installed {
        if let Some(app) = catalog.iter().find(|a| a.slug == inst.slug) {
            let ch = ReleaseChannel::from_str_lossy(&inst.channel);
            if let Some(rel) = pick_latest_release_for_channel(app, ch) {
                if is_newer_version(&inst.tag, &rel.tag, ch) {
                    list.push((app, inst, rel));
                }
            }
        }
    }
    list
}

pub fn show(
    ui: &mut egui::Ui,
    catalog: &[AppEntry],
    installed: &[InstalledApp],
    send_cmd: &dyn Fn(AppCommand),
) {
    let updates = compute_updates(catalog, installed);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("UPDATES")
                .size(16.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !updates.is_empty() && widgets::primary_button(ui, "UPDATE ALL", true).clicked() {
                send_cmd(AppCommand::UpdateAll);
            }
            if widgets::outline_button(ui, "CHECK UPDATES", true).clicked() {
                send_cmd(AppCommand::SyncCatalog {
                    force_github_fallback: false,
                });
            }
        });
    });

    ui.add_space(10.0);

    if updates.is_empty() {
        Frame::new()
            .fill(theme::BG_ELEVATED)
            .stroke(Stroke::new(1.0_f32, theme::BORDER))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(12, 12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("All installed apps are up to date.")
                        .size(12.5)
                        .color(theme::OK),
                );
            });
        return;
    }

    for (app, inst, rel) in updates {
        Frame::new()
            .fill(theme::BG_ELEVATED)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_ACCENT))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&app.name)
                                    .size(13.5)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            widgets::chip(ui, &format!("{} → {}", inst.tag, rel.tag));
                        });
                        ui.label(
                            RichText::new(&rel.title)
                                .size(11.5)
                                .color(theme::TEXT_SECONDARY),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::primary_button(ui, "UPDATE", true).clicked() {
                            send_cmd(AppCommand::InstallOrUpdate {
                                slug: app.slug.clone(),
                                tag: rel.tag.clone(),
                                allow_missing_digest: false,
                            });
                        }
                    });
                });
            });
        ui.add_space(8.0);
    }
}
