use egui::{Align2, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Vec2};

use crate::application::events::ConsoleEntry;
use crate::domain::enums::{AppStatus, LogLevel};
use crate::presentation::theme;

pub fn status_color(status: AppStatus) -> Color32 {
    match status {
        AppStatus::Available => theme::OK,
        AppStatus::Beta => theme::WARN,
        AppStatus::ComingSoon => theme::WARN,
    }
}

pub fn badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 100);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(10.0).strong().color(color));
        });
}

pub fn chip(ui: &mut egui::Ui, label: &str) {
    Frame::new()
        .fill(theme::BG_INSET)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(10.5).color(theme::TEXT_SECONDARY));
        });
}

pub fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let text = RichText::new(label).size(11.5).strong().color(if enabled {
        theme::ACCENT_TEXT_ON
    } else {
        theme::TEXT_MUTED
    });
    let btn = egui::Button::new(text)
        .fill(if enabled {
            theme::ACCENT
        } else {
            theme::BG_ELEVATED
        })
        .stroke(Stroke::new(
            1.0_f32,
            if enabled {
                theme::ACCENT
            } else {
                theme::BORDER
            },
        ))
        .corner_radius(CornerRadius::ZERO)
        .min_size(Vec2::new(0.0, 30.0));
    let resp = ui.add_enabled(enabled, btn);
    if enabled && resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, theme::ACCENT_HOVER),
            egui::StrokeKind::Inside,
        );
    }
    resp
}

pub fn outline_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let text = RichText::new(label).size(11.5).color(if enabled {
        theme::TEXT
    } else {
        theme::TEXT_MUTED
    });
    let btn = egui::Button::new(text)
        .fill(theme::BG_ELEVATED)
        .stroke(Stroke::new(
            1.0_f32,
            if enabled {
                theme::BORDER_ACCENT
            } else {
                theme::BORDER
            },
        ))
        .corner_radius(CornerRadius::ZERO)
        .min_size(Vec2::new(0.0, 30.0));
    ui.add_enabled(enabled, btn)
}

pub fn danger_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let text = RichText::new(label).size(11.5).strong().color(if enabled {
        theme::DANGER
    } else {
        theme::TEXT_MUTED
    });
    let bg = Color32::from_rgba_unmultiplied(
        theme::DANGER.r(),
        theme::DANGER.g(),
        theme::DANGER.b(),
        24,
    );
    let btn = egui::Button::new(text)
        .fill(bg)
        .stroke(Stroke::new(
            1.0_f32,
            if enabled {
                theme::DANGER
            } else {
                theme::BORDER
            },
        ))
        .corner_radius(CornerRadius::ZERO)
        .min_size(Vec2::new(0.0, 30.0));
    ui.add_enabled(enabled, btn)
}

pub fn meta_cell(ui: &mut egui::Ui, key: &str, value: &str, value_color: Color32, width: f32) {
    Frame::new()
        .fill(theme::BG_INSET)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width((width - 22.0).max(80.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(key).size(9.5).color(theme::TEXT_MUTED));
                ui.label(RichText::new(value).size(12.0).color(value_color));
            });
        });
}

pub fn sharp_progress_bar(ui: &mut egui::Ui, fraction: f32, height: f32, label: Option<&str>) {
    let frac = fraction.clamp(0.0, 1.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme::BG_INSET);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, theme::BORDER),
        egui::StrokeKind::Inside,
    );

    if frac > 0.0 {
        let mut fill_rect = rect;
        fill_rect.max.x = rect.min.x + rect.width() * frac;
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::ZERO, theme::ACCENT);
    }

    if let Some(txt) = label {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            txt,
            egui::FontId::monospace(10.5),
            if frac > 0.55 {
                theme::ACCENT_TEXT_ON
            } else {
                theme::TEXT
            },
        );
    }
}

pub fn console_pane(ui: &mut egui::Ui, entries: &[ConsoleEntry], max_height: f32) {
    Frame::new()
        .fill(theme::BG_INSET)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("activity_console_scroll")
                .max_height(max_height)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if entries.is_empty() {
                        ui.label(
                            RichText::new("[--:--:--] Waiting for engine events...")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                    }
                    for entry in entries {
                        let color = match entry.level {
                            LogLevel::Info => theme::TEXT_SECONDARY,
                            LogLevel::Ok => theme::OK,
                            LogLevel::Warn => theme::WARN,
                            LogLevel::Error => theme::DANGER,
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(format!("[{}]", entry.timestamp))
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.label(RichText::new(&entry.msg).size(11.0).color(color));
                        });
                    }
                });
        });
}

pub fn format_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec <= 0.0 {
        "—".to_string()
    } else {
        format!("{}/s", format_bytes(bytes_per_sec as u64))
    }
}

pub fn app_monogram(ui: &mut egui::Ui, name: &str, size: f32) {
    let letter = name
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme::BG_INSET);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, theme::BORDER_ACCENT),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        egui::FontId::monospace(size * 0.45),
        theme::ACCENT,
    );
}
