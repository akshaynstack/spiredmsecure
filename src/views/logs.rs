use crate::model::Snapshot;
use crate::theme::*;
use crate::widgets::*;
use egui::{Align, Align2, Layout, RichText, ScrollArea, Sense, Ui};

pub fn show(ui: &mut Ui, snap: &Snapshot) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("ACTIVITY LOG").font(display(32.0)).color(TEXT));
        ui.add_space(4.0);
        pill(
            ui,
            &format!("{} EVENTS", snap.feed.len()),
            ACCENT,
            accent_bg(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("last update {}", snap.updated))
                    .font(mono(10.5))
                    .color(MUTED),
            );
        });
    });
    ui.add_space(10.0);

    let table_h = (ui.available_height() - 8.0).max(220.0);

    card(ui, |ui| {
        if snap.feed.is_empty() {
            ui.label(
                RichText::new("No events recorded yet. The guard publishes an entry when a finding appears or clears.")
                    .font(body(12.5))
                    .color(MUTED),
            );
            return;
        }
        ScrollArea::vertical()
            .id_salt("log_list")
            .max_height(table_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for item in snap.feed.iter().rev() {
                    let color = sev_color(item.severity);
                    let (rect, _resp, p) = row_frame(ui, 28.0, false, false);
                    let base = rect.left();
                    paint_cell(
                        &p,
                        base + 10.0,
                        rect,
                        &item.time,
                        mono(10.5),
                        MUTED,
                        false,
                    );
                    let (dot, _) = (
                        egui::Rect::from_center_size(
                            egui::Pos2::new(base + 86.0, rect.center().y),
                            egui::vec2(8.0, 8.0),
                        ),
                        Sense::hover(),
                    );
                    p.circle_filled(dot.center(), 3.5, color);
                    p.text(
                        egui::Pos2::new(base + 100.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        item.severity.label(),
                        display(11.0),
                        color,
                    );
                    let text_w = ui.available_width() - 190.0;
                    paint_cell(
                        &p,
                        base + 172.0,
                        rect,
                        &fit(&item.text, text_w.max(120.0), 12.0),
                        body(12.0),
                        if matches!(item.severity, crate::model::Severity::Info) {
                            TEXT
                        } else {
                            color
                        },
                        false,
                    );
                }
            });
    });
}
