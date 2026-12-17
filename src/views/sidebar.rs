use crate::model::{Action, Severity, Snapshot};
use crate::theme::*;
use crate::widgets::*;
use egui::{Align2, Color32, Layout, Pos2, RichText, Sense, Stroke, Ui};

pub fn show(ui: &mut Ui, snap: &Snapshot, action: &mut Option<Action>) {
    live_guard_card(ui, snap, action);
    ui.add_space(12.0);
    health_card(ui, snap);
    ui.add_space(14.0);
    feed_section(ui, snap);
}

fn live_guard_card(ui: &mut Ui, snap: &Snapshot, action: &mut Option<Action>) {
    let clean = snap.findings.is_empty();
    glass_card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("LIVE GUARD").font(display(21.0)).color(TEXT));
            right_aligned(ui, 20.0, |ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
                ui.painter().circle_filled(
                    r.center(),
                    3.2,
                    if clean { GREEN } else { DANGER },
                );
                ui.label(
                    RichText::new(if clean { "ACTIVE" } else { "ALERT" })
                        .font(nav(12.0))
                        .color(if clean { GREEN } else { DANGER }),
                );
            });
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "It runs on this PC, watching processes, sockets and persistence in real time.",
            )
            .font(body(11.5))
            .color(MUTED),
        );
        ui.add_space(10.0);
        let full = ui.available_width();
        let bw = ((full - 8.0) * 0.5).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if primary_button_sized(ui, "SCAN NOW", egui::vec2(bw, 36.0)).clicked() {
                *action = Some(Action::ScanNow);
            }
            if ghost_button_sized(ui, "CLEANUP", egui::vec2(bw, 36.0)).clicked() {
                *action = Some(Action::Cleanup);
            }
        });
    });
}

fn health_card(ui: &mut Ui, snap: &Snapshot) {
    glass_card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("SYSTEM HEALTH").font(display(21.0)).color(TEXT));
            right_aligned(ui, 20.0, |ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.2, GREEN);
                ui.label(RichText::new("LIVE").font(nav(12.0)).color(GREEN));
            });
        });
        ui.add_space(10.0);

        metric_row(ui, "CPU", snap.cpu_pct, format!("{:.0}%", snap.cpu_pct), ACCENT);
        ui.add_space(9.0);
        let (gpu_pct, gpu_label) = if snap.gpu_available {
            (snap.gpu_pct, format!("{:.0}%", snap.gpu_pct))
        } else {
            (0.0, "N/A".to_string())
        };
        metric_row(ui, "GPU", gpu_pct, gpu_label, INFO);
        ui.add_space(9.0);
        metric_row(
            ui,
            "RAM",
            snap.ram_pct(),
            format!("{:.0}%", snap.ram_pct()),
            if snap.ram_pct() > 85.0 {
                WARNING
            } else {
                Color32::from_rgb(232, 232, 240)
            },
        );

        ui.add_space(12.0);
        divider(ui);
        ui.add_space(10.0);

        // Stats row — painted manually so the three columns never overlap.
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 44.0), Sense::hover());
        let p = ui.painter().clone();
        let col_w = w / 3.0;
        let stats: [(&str, String); 3] = [
            ("PROCS", format!("{}", snap.process_count)),
            ("SOCKETS", format!("{}", snap.connection_count)),
            ("PERSIST", format!("{}", snap.persistence_count)),
        ];
        for (i, (label, value)) in stats.iter().enumerate() {
            let x = rect.left() + col_w * i as f32 + 2.0;
            if i > 0 {
                let dx = rect.left() + col_w * i as f32 - 4.0;
                p.line_segment(
                    [
                        Pos2::new(dx, rect.top() + 8.0),
                        Pos2::new(dx, rect.bottom() - 8.0),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
                );
            }
            p.text(
                Pos2::new(x, rect.top() + 11.0),
                Align2::LEFT_CENTER,
                value,
                display(22.0),
                TEXT,
            );
            p.text(
                Pos2::new(x, rect.top() + 32.0),
                Align2::LEFT_CENTER,
                *label,
                nav(11.0),
                MUTED,
            );
        }

        ui.add_space(10.0);
        divider(ui);
        ui.add_space(8.0);

        ui.label(
            RichText::new("SYSTEM LOAD  ·  LAST 60 SEC")
                .font(nav(12.0))
                .color(MUTED),
        );
        ui.add_space(4.0);
        let cpu: Vec<f32> = snap.cpu_history.iter().copied().collect();
        let gpu: Vec<f32> = snap.gpu_history.iter().copied().collect();
        let mut series: Vec<(&[f32], Color32)> = vec![(cpu.as_slice(), ACCENT)];
        if snap.gpu_available {
            series.push((gpu.as_slice(), INFO));
        }
        line_chart(ui, egui::vec2(w, 96.0), &series);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r1, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r1.center(), 3.2, ACCENT);
            ui.label(
                RichText::new(format!("CPU {:.0}%", snap.cpu_pct))
                    .font(nav(11.5))
                    .color(MUTED),
            );
            ui.add_space(8.0);
            if snap.gpu_available {
                let (r2, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(r2.center(), 3.2, INFO);
                ui.label(
                    RichText::new(format!("GPU {:.0}%", snap.gpu_pct))
                        .font(nav(11.5))
                        .color(MUTED),
                );
            } else {
                ui.label(
                    RichText::new("GPU counter unavailable")
                        .font(nav(11.5))
                        .color(DIM),
                );
            }
        });
    });
}

fn metric_row(ui: &mut Ui, label: &str, pct: f32, value: String, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (lrect, _) = ui.allocate_exact_size(egui::vec2(34.0, 18.0), Sense::hover());
        ui.painter().text(
            lrect.left_center(),
            Align2::LEFT_CENTER,
            label,
            nav(15.0),
            TEXT,
        );
        let bar_w = (ui.available_width() - 46.0).max(60.0);
        ui.allocate_ui_with_layout(
            egui::vec2(bar_w, 18.0),
            Layout::left_to_right(egui::Align::Center),
            |ui| {
                bar(ui, bar_w, 5.0, pct, color);
            },
        );
        let (vrect, _) = ui.allocate_exact_size(egui::vec2(40.0, 18.0), Sense::hover());
        ui.painter().text(
            vrect.right_center(),
            Align2::RIGHT_CENTER,
            value,
            mono(11.5),
            TEXT,
        );
    });
}

fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 1.0),
        Sense::hover(),
    );
    ui.painter().rect_filled(
        rect,
        0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 18),
    );
}

fn feed_section(ui: &mut Ui, snap: &Snapshot) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("LIVE FEED").font(display(21.0)).color(TEXT));
        right_aligned(ui, 20.0, |ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
            let pulse = 0.55 + 0.45 * ((ui.input(|i| i.time) as f32 * 2.0).sin());
            ui.painter().circle_filled(
                r.center(),
                3.2,
                Color32::from_rgba_unmultiplied(72, 220, 128, (140.0 + 115.0 * pulse) as u8),
            );
            ui.label(RichText::new("LIVE").font(nav(12.0)).color(GREEN));
        });
    });
    ui.add_space(8.0);

    if snap.feed.is_empty() {
        ui.label(
            RichText::new("Listening for events…")
                .font(body(11.5))
                .color(MUTED),
        );
        return;
    }

    let w = ui.available_width();
    glass_card(ui, |ui| {
        let inner_w = ui.available_width();
        for (idx, item) in snap.feed.iter().rev().take(14).enumerate() {
            let color = match item.severity {
                Severity::Info => MUTED,
                s => sev_color(s),
            };
            let glyph = match item.severity {
                Severity::Critical | Severity::High => "!",
                Severity::Medium | Severity::Low => "!",
                Severity::Info => "i",
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 9.0;
                let (brect, _) =
                    ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(
                    brect,
                    4,
                    if matches!(item.severity, Severity::Info) {
                        ACCENT_DIM
                    } else {
                        color
                    },
                );
                p.text(
                    brect.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    display(13.0),
                    Color32::WHITE,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(
                            RichText::new(match item.severity {
                                Severity::Info => "GUARD",
                                _ => "ALERT",
                            })
                            .font(nav(12.5))
                            .color(TEXT),
                        );
                        ui.label(
                            RichText::new(format!("· {}", item.time))
                                .font(nav(11.5))
                                .color(DIM),
                        );
                    });
                    ui.label(
                        RichText::new(fit(&item.text, inner_w - 28.0, 11.5))
                            .font(body(11.5))
                            .color(if matches!(item.severity, Severity::Info) {
                                MUTED
                            } else {
                                color
                            }),
                    );
                });
            });
            if idx + 1 < 14 {
                ui.add_space(4.0);
                let (r, _) = ui.allocate_exact_size(
                    egui::vec2(inner_w, 1.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(r, 0, BORDER_SOFT);
                ui.add_space(4.0);
            }
        }
    });
    let _ = w;
}
