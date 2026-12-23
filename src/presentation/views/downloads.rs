use std::collections::HashMap;

use egui::{CornerRadius, Frame, Margin, RichText, Stroke};

use crate::application::events::AppCommand;
use crate::domain::enums::TaskPhase;
use crate::presentation::app::{FinishedTransfer, TransferState};
use crate::presentation::{theme, widgets};

pub fn show(
    ui: &mut egui::Ui,
    active: &HashMap<String, TransferState>,
    finished: &[FinishedTransfer],
    send_cmd: &dyn Fn(AppCommand),
) {
    ui.label(
        RichText::new("DOWNLOADS QUEUE")
            .size(16.0)
            .strong()
            .color(theme::TEXT),
    );
    ui.add_space(8.0);

    if active.is_empty() {
        Frame::new()
            .fill(theme::BG_ELEVATED)
            .stroke(Stroke::new(1.0_f32, theme::BORDER))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::symmetric(12, 12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No active downloads or installations.")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            });
    } else {
        for transfer in active.values() {
            let frac = transfer
                .total
                .filter(|t| *t > 0)
                .map(|t| transfer.downloaded as f32 / t as f32)
                .unwrap_or(0.0);
            Frame::new()
                .fill(theme::BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_ACCENT))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} {}", transfer.slug, transfer.tag))
                                .size(13.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        widgets::badge(ui, transfer.phase.label(), theme::ACCENT);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::danger_button(
                                ui,
                                "CANCEL",
                                transfer.phase == TaskPhase::Downloading,
                            )
                            .clicked()
                            {
                                send_cmd(AppCommand::CancelDownload {
                                    slug: transfer.slug.clone(),
                                });
                            }
                        });
                    });
                    ui.add_space(6.0);
                    let lbl = match transfer.total {
                        Some(tot) if tot > 0 => format!(
                            "{:.0}% · {} / {} · {}",
                            frac * 100.0,
                            widgets::format_bytes(transfer.downloaded),
                            widgets::format_bytes(tot),
                            widgets::format_speed(transfer.bytes_per_sec)
                        ),
                        _ => format!(
                            "{} · {}",
                            widgets::format_bytes(transfer.downloaded),
                            widgets::format_speed(transfer.bytes_per_sec)
                        ),
                    };
                    widgets::sharp_progress_bar(ui, frac, 22.0, Some(&lbl));
                });
            ui.add_space(8.0);
        }
    }

    if !finished.is_empty() {
        ui.add_space(12.0);
        ui.label(
            RichText::new("RECENT ACTIVITY")
                .size(11.0)
                .strong()
                .color(theme::TEXT_MUTED),
        );
        ui.add_space(4.0);
        for item in finished.iter().rev().take(12) {
            Frame::new()
                .fill(theme::BG_INSET)
                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&item.slug).size(12.0).color(theme::TEXT));
                        widgets::chip(ui, &item.tag);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            widgets::badge(
                                ui,
                                if item.ok {
                                    "DONE"
                                } else {
                                    "FAILED / CANCELLED"
                                },
                                if item.ok { theme::OK } else { theme::DANGER },
                            );
                        });
                    });
                });
            ui.add_space(4.0);
        }
    }
}
