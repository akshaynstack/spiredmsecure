use crate::model::{Action, Snapshot, Tab};
use crate::theme::*;
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui};

pub fn show(
    ui: &mut Ui,
    snap: &Snapshot,
    go: &mut Option<Tab>,
    action: &mut Option<Action>,
) {
    let full_w = ui.available_width();
    let gap = 12.0;

    // ------------------------------------------------------------------
    // Row A: hero browse card | latest sweep | two stacked stat cards
    // ------------------------------------------------------------------
    let col3_w = 196.0f32.min((full_w * 0.22).max(168.0));
    let col1_w = ((full_w - col3_w - gap * 2.0) * 0.44).floor();
    let col2_w = (full_w - col3_w - col1_w - gap * 2.0).max(260.0);
    let row_h = 156.0;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(col1_w, row_h),
            Layout::top_down(egui::Align::Min),
            |ui| {
                browse_card(ui, snap, col1_w, row_h, action);
            },
        );
        ui.add_space(gap);
        ui.allocate_ui_with_layout(
            egui::vec2(col2_w, row_h),
            Layout::top_down(egui::Align::Min),
            |ui| {
                latest_sweep_card(ui, snap, col2_w, row_h, action);
            },
        );
        ui.add_space(gap);
        ui.allocate_ui_with_layout(
            egui::vec2(col3_w, row_h),
            Layout::top_down(egui::Align::Min),
            |ui| {
                stat_stack(ui, snap, col3_w, row_h);
            },
        );
    });

    ui.add_space(16.0);

    // ------------------------------------------------------------------
    // Section: ACTIVE THREATS
    // ------------------------------------------------------------------
    section_header_row(ui, "ACTIVE THREATS", snap.findings.is_empty(), go);

    ui.add_space(8.0);
    featured_threat_card(ui, snap, full_w, 148.0, action);

    ui.add_space(10.0);
    mini_strip(ui, snap, full_w, 46.0);

    ui.add_space(16.0);

    // ------------------------------------------------------------------
    // Bottom row: TOP PROCESSES | TOP CONNECTIONS
    // ------------------------------------------------------------------
    let left_w = ((full_w - gap) * 0.56).floor();
    let right_w = full_w - left_w - gap;
    let bottom_h = 286.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, bottom_h),
            Layout::top_down(egui::Align::Min),
            |ui| {
                top_processes(ui, snap, go, left_w, bottom_h);
            },
        );
        ui.add_space(gap);
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, bottom_h),
            Layout::top_down(egui::Align::Min),
            |ui| {
                top_connections(ui, snap, go, right_w, bottom_h);
            },
        );
    });
}

// ---------------------------------------------------------------------------
// Row A cards
// ---------------------------------------------------------------------------
fn browse_card(ui: &mut Ui, snap: &Snapshot, w: f32, h: f32, action: &mut Option<Action>) {
    let clean = snap.findings.is_empty();
    panel_hero(ui, egui::vec2(w, h), true, 16.0, |ui| {
        ui.label(
            RichText::new(format!("RISK {}", snap.risk_score()))
                .font(nav(12.5))
                .color(MUTED),
        );
        ui.add_space(4.0);
        let (line1, line2) = if clean {
            ("SYSTEM", "PROTECTED")
        } else {
            ("THREATS", "DETECTED")
        };
        ui.label(RichText::new(line1).font(display(40.0)).color(TEXT));
        ui.label(RichText::new(line2).font(display(40.0)).color(TEXT));
        // play-style round button bottom-right -> triggers a scan
        let rect = ui.max_rect();
        let c = Pos2::new(rect.right() - 20.0, rect.bottom() - 18.0);
        let hit = Rect::from_center_size(c, egui::vec2(40.0, 40.0));
        let resp = ui
            .interact(hit, ui.scope_id().with("hero_scan_play"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Scan now");
        let p = ui.painter();
        let r = if resp.hovered() { 19.5 } else { 18.0 };
        if resp.hovered() {
            p.circle_filled(c, r + 3.0, Color32::from_rgba_unmultiplied(255, 255, 255, 40));
        }
        p.circle_filled(c, r, Color32::from_rgb(248, 248, 250));
        p.circle_filled(
            Pos2::new(c.x - 5.0, c.y - 6.0),
            8.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 120),
        );
        draw_icon(p, Pos2::new(c.x + 1.5, c.y), 7.5, Icon::Play, Color32::from_rgb(10, 10, 12));
        if resp.clicked() {
            *action = Some(Action::ScanNow);
        }
    });
}

fn latest_sweep_card(
    ui: &mut Ui,
    snap: &Snapshot,
    w: f32,
    h: f32,
    action: &mut Option<Action>,
) {
    let clean = snap.findings.is_empty();
    panel(
        ui,
        egui::vec2(w, h),
        SURFACE,
        BORDER_SOFT,
        16.0,
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    RichText::new("LATEST SWEEP")
                        .font(nav(12.5))
                        .color(MUTED),
                );
                right_aligned(ui, 16.0, |ui| {
                    ui.label(
                        RichText::new(format!("updated {}", snap.updated))
                            .font(nav(12.0))
                            .color(DIM),
                    );
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                icon_badge(ui, 38.0, "S");
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(if clean { "ALL CLEAR" } else { "THREATS FOUND" })
                            .font(display(24.0))
                            .color(if clean { TEXT } else { DANGER }),
                    );
                    let sub_w = (w - 32.0 - 48.0 - 14.0).max(140.0);
                    ui.label(
                        RichText::new(fit(
                            &format!(
                                "Risk {}/100 · {} processes · {} sockets monitored",
                                snap.risk_score(),
                                snap.process_count,
                                snap.connection_count
                            ),
                            sub_w,
                            11.0,
                        ))
                        .font(body(11.0))
                        .color(MUTED),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
                        ui.painter().circle_filled(
                            r.center(),
                            3.0,
                            if clean { GREEN } else { DANGER },
                        );
                        ui.label(
                            RichText::new(if clean { "ARMED" } else { "ATTENTION" })
                                .font(nav(11.5))
                                .color(if clean { GREEN } else { DANGER }),
                        );
                        ui.label(
                            RichText::new(format!("· sweep #{}", snap.scan_count))
                                .font(nav(11.5))
                                .color(DIM),
                        );
                    });
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} procs  ·  {} sockets  ·  {} persistence",
                        snap.process_count, snap.connection_count, snap.persistence_count
                    ))
                    .font(nav(12.0))
                    .color(MUTED),
                );
                right_aligned(ui, 30.0, |ui| {
                    if ghost_button_sized(ui, "SCAN NOW", egui::vec2(104.0, 30.0)).clicked() {
                        *action = Some(Action::ScanNow);
                    }
                });
            });
        },
    );
}

fn stat_stack(ui: &mut Ui, snap: &Snapshot, w: f32, h: f32) {
    let gap = 12.0;
    let card_h = ((h - gap) * 0.5).floor();

    stat_card(
        ui,
        w,
        card_h,
        "THREATS",
        &format!("{}", snap.findings.len()),
        snap.findings.is_empty(),
        if snap.findings.is_empty() { GREEN } else { DANGER },
        Icon::Heart,
        if snap.findings.is_empty() {
            "active findings · live".to_string()
        } else {
            format!("{} high priority", snap.critical_count())
        },
        if snap.findings.is_empty() { MUTED } else { DANGER },
    );
    ui.add_space(gap);
    stat_card(
        ui,
        w,
        card_h,
        "PERSISTENCE",
        &format!("{}", snap.persistence_count),
        true,
        TEXT,
        Icon::Clock,
        "run keys · startup · tasks".to_string(),
        MUTED,
    );
}

#[allow(clippy::too_many_arguments)]
fn stat_card(
    ui: &mut Ui,
    w: f32,
    h: f32,
    label: &str,
    value: &str,
    accent_value: bool,
    value_color: Color32,
    icon: Icon,
    caption: String,
    caption_color: Color32,
) {
    panel(ui, egui::vec2(w, h), SURFACE, BORDER_SOFT, 13.0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(label).font(display(19.0)).color(TEXT));
            ui.label(
                RichText::new(value)
                    .font(display(19.0))
                    .color(if accent_value { ACCENT } else { value_color }),
            );
            right_aligned(ui, 22.0, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
                draw_icon(
                    ui.painter(),
                    rect.center(),
                    7.0,
                    icon,
                    Color32::from_rgb(120, 120, 132),
                );
            });
        });
        ui.add_space(2.0);
        ui.label(
            RichText::new(fit(&caption, w - 26.0, 10.5))
                .font(body(10.5))
                .color(caption_color),
        );
    });
}

// ---------------------------------------------------------------------------
// Active threats
// ---------------------------------------------------------------------------
fn section_header_row(ui: &mut Ui, title: &str, clean: bool, go: &mut Option<Tab>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new(title).font(display(23.0)).color(TEXT));
        orbit_icon(ui, 18.0, ACCENT, ACCENT, Icon::Shield, Color32::WHITE);
        right_aligned(ui, 24.0, |ui| {
            let label = if clean { "WATCHLIST  ›" } else { "SEE ALL  ›" };
            if link_button(ui, label).clicked() {
                *go = Some(if clean { Tab::Persistence } else { Tab::Processes });
            }
        });
    });
}

fn featured_threat_card(
    ui: &mut Ui,
    snap: &Snapshot,
    w: f32,
    h: f32,
    action: &mut Option<Action>,
) {
    let clean = snap.findings.is_empty();
    let badge_color = if clean { ACCENT } else { DANGER };
    let title = if clean {
        "ALL CLEAR — SYSTEM PROTECTED".to_string()
    } else {
        snap.findings[0].title.to_uppercase()
    };
    let subtitle = if clean {
        "No malicious processes, C2 connections or persistence IOCs detected.".to_string()
    } else {
        snap.findings[0].detail.clone()
    };
    let glyph = if clean { "S" } else { "!" };

    panel_hero(ui, egui::vec2(w, h), true, 18.0, |ui| {
        // watermark
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        p.text(
            Pos2::new(rect.right() - 34.0, rect.center().y + 6.0),
            Align2::RIGHT_CENTER,
            "S",
            display(150.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 12),
        );

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (badge_rect, _) =
                ui.allocate_exact_size(egui::vec2(62.0, 62.0), Sense::hover());
            {
                let p = ui.painter();
                p.rect_filled(badge_rect, 5, badge_color);
                p.text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    display(38.0),
                    Color32::WHITE,
                );
            }
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(fit(&title, w - 300.0, 32.0))
                        .font(display(31.0))
                        .color(TEXT),
                );
                ui.label(
                    RichText::new(fit(&subtitle, w - 300.0, 11.5))
                        .font(body(11.5))
                        .color(Color32::from_rgb(214, 196, 200)),
                );
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    orbit_icon(
                        ui,
                        16.0,
                        Color32::TRANSPARENT,
                        Color32::TRANSPARENT,
                        Icon::Activity,
                        MUTED,
                    );
                    ui.label(
                        RichText::new(format!(
                            "{} processes   ·   {} sockets",
                            snap.process_count, snap.connection_count
                        ))
                        .font(nav(12.5))
                        .color(MUTED),
                    );
                });
            });
            right_aligned(ui, 62.0, |ui| {
                ui.vertical(|ui| {
                    ui.with_layout(Layout::top_down(egui::Align::Max), |ui| {
                        ui.label(
                            RichText::new("RISK SCORE")
                                .font(nav(11.5))
                                .color(MUTED),
                        );
                        ui.label(
                            RichText::new(format!("{}", snap.risk_score()))
                                .font(display(34.0))
                                .color(TEXT),
                        );
                        ui.label(RichText::new("/ 100").font(nav(11.0)).color(DIM));
                    });
                });
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let label = if clean { "RUN CLEANUP" } else { "CLEAN THREATS" };
            if primary_button_sized(ui, label, egui::vec2(148.0, 34.0)).clicked() {
                *action = Some(Action::Cleanup);
            }
            let (r, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::click());
            let resp = resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Scan now");
            let p = ui.painter();
            p.rect_filled(
                r,
                12,
                if resp.hovered() {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 42)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                },
            );
            p.rect_stroke(
                r,
                12,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 44)),
                egui::StrokeKind::Inside,
            );
            draw_icon(p, r.center(), 7.0, Icon::Refresh, TEXT);
            if resp.clicked() {
                *action = Some(Action::ScanNow);
            }
            right_aligned(ui, 34.0, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.with_layout(Layout::top_down(egui::Align::Max), |ui| {
                        ui.label(
                            RichText::new("SWEEPS COMPLETED")
                                .font(nav(11.0))
                                .color(MUTED),
                        );
                        ui.label(
                            RichText::new(format!("{}", snap.scan_count))
                                .font(display(22.0))
                                .color(TEXT),
                        );
                    });
                });
            });
        });
    });
}

fn mini_strip(ui: &mut Ui, snap: &Snapshot, full_w: f32, h: f32) {
    let gap = 10.0;
    let card_w = ((full_w - gap * 2.0) / 3.0).floor();
    let watch: [(&str, &str); 3] = [
        ("R", "REGMASM LOLBIN"),
        ("C", "C2 BLOCKLIST 130.12.183.48"),
        ("T", "TASK MASQUERADE"),
    ];
    let titles: Vec<String> = if snap.findings.is_empty() {
        watch.iter().map(|(_, t)| (*t).to_string()).collect()
    } else {
        snap.findings
            .iter()
            .take(3)
            .map(|f| f.title.to_uppercase())
            .collect()
    };

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        for (i, title) in titles.iter().enumerate() {
            if i > 0 {
                ui.add_space(gap);
            }
            let selected = i == 0 && !snap.findings.is_empty();
            let alert = !snap.findings.is_empty();
            let (rect, _) = ui.allocate_exact_size(egui::vec2(card_w, h), Sense::hover());
            let p = ui.painter().clone();
            paint_glass(
                &p,
                rect,
                12,
                if selected {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 24)
                } else {
                    SURFACE
                },
                if selected {
                    Color32::from_rgba_unmultiplied(255, 140, 160, 90)
                } else {
                    GLASS_BORDER
                },
                false,
            );
            if selected {
                let strip = Rect::from_min_max(
                    Pos2::new(rect.left() + 1.0, rect.top() + 10.0),
                    Pos2::new(rect.left() + 4.0, rect.bottom() - 10.0),
                );
                p.rect_filled(strip, 2, ACCENT);
            }
            let inner = rect.shrink2(egui::vec2(12.0, 8.0));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(egui::Align::Center)),
            );
            let glyph = if alert {
                titles
                    .get(i)
                    .and_then(|t| t.chars().next())
                    .unwrap_or('!')
                    .to_string()
            } else {
                watch[i].0.to_string()
            };
            let (brect, _) =
                child.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
            let bp = child.painter();
            bp.rect_filled(brect, 4, if alert { ACCENT } else { ACCENT_DIM });
            bp.text(
                brect.center(),
                Align2::CENTER_CENTER,
                &glyph,
                display(15.0),
                Color32::WHITE,
            );
            child.add_space(8.0);
            child.label(
                RichText::new(fit(title, card_w - 60.0, 17.0))
                    .font(display(17.0))
                    .color(TEXT),
            );
        }
    });
}

// ---------------------------------------------------------------------------
// Bottom row
// ---------------------------------------------------------------------------
fn top_processes(ui: &mut Ui, snap: &Snapshot, go: &mut Option<Tab>, w: f32, h: f32) {
    panel(ui, egui::vec2(w, h), SURFACE, BORDER_SOFT, 16.0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("TOP PROCESSES").font(display(23.0)).color(TEXT));
            right_aligned(ui, 24.0, |ui| {
                if link_button(ui, "SEE ALL  ›").clicked() {
                    *go = Some(Tab::Processes);
                }
            });
        });
        ui.label(
            RichText::new("RIGHT NOW  ·  ALL CORES")
                .font(nav(11.5))
                .color(DIM),
        );
        ui.add_space(8.0);

        let rows: Vec<_> = snap.processes.iter().filter(|p| p.pid != 0).take(5).collect();
        if rows.is_empty() {
            ui.label(
                RichText::new("Waiting for first telemetry sweep…")
                    .font(body(12.0))
                    .color(MUTED),
            );
            return;
        }
        let inner_w = w - 32.0;
        for (i, p) in rows.iter().enumerate() {
            let row_h = 43.0;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(inner_w, row_h), Sense::click());
            let pnt = ui.painter().clone();
            if resp.hovered() {
                pnt.rect_filled(rect, 4, SURFACE_ELEVATED);
            } else if i > 0 {
                pnt.line_segment(
                    [
                        Pos2::new(rect.left(), rect.top()),
                        Pos2::new(rect.right(), rect.top()),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
                );
            }
            let cy = rect.center().y;
            let base = rect.left();
            pnt.text(
                Pos2::new(base + 8.0, cy),
                Align2::LEFT_CENTER,
                format!("{}", i + 1),
                display(19.0),
                TEXT,
            );
            let brect = Rect::from_min_size(
                Pos2::new(base + 34.0, cy - 14.0),
                egui::vec2(28.0, 28.0),
            );
            pnt.rect_filled(brect, 4, if p.suspicious { DANGER } else { ACCENT });
            let letter = p
                .name
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .next()
                .unwrap_or('?');
            pnt.text(
                brect.center(),
                Align2::CENTER_CENTER,
                letter.to_string(),
                display(17.0),
                Color32::WHITE,
            );
            pnt.text(
                Pos2::new(base + 74.0, cy - 8.0),
                Align2::LEFT_CENTER,
                fit(&p.name, inner_w - 74.0 - 140.0, 16.5),
                display(16.5),
                if p.suspicious { DANGER } else { TEXT },
            );
            pnt.text(
                Pos2::new(base + 74.0, cy + 10.0),
                Align2::LEFT_CENTER,
                fit(&format!("PID {}", p.pid), inner_w - 74.0 - 140.0, 10.5),
                body(10.5),
                MUTED,
            );
            pnt.text(
                Pos2::new(base + inner_w - 8.0, cy - 8.0),
                Align2::RIGHT_CENTER,
                format!("{:.1}%", p.cpu),
                display(17.0),
                if p.cpu > 20.0 { ACCENT_SOFT } else { TEXT },
            );
            pnt.text(
                Pos2::new(base + inner_w - 8.0, cy + 10.0),
                Align2::RIGHT_CENTER,
                format!("peak {}", format_bytes(p.memory)),
                body(10.5),
                MUTED,
            );
            if resp.clicked() {
                *go = Some(Tab::Processes);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
    });
}

fn top_connections(ui: &mut Ui, snap: &Snapshot, go: &mut Option<Tab>, w: f32, h: f32) {
    panel(ui, egui::vec2(w, h), SURFACE, BORDER_SOFT, 16.0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("TOP CONNECTIONS").font(display(23.0)).color(TEXT));
            right_aligned(ui, 24.0, |ui| {
                if link_button(ui, "SEE ALL  ›").clicked() {
                    *go = Some(Tab::Network);
                }
            });
        });
        ui.label(
            RichText::new("ESTABLISHED SOCKETS  ·  LIVE")
                .font(nav(11.5))
                .color(DIM),
        );
        ui.add_space(8.0);

        let rows: Vec<_> = snap
            .connections
            .iter()
            .filter(|c| c.state != "LISTEN")
            .take(4)
            .collect();
        if rows.is_empty() {
            ui.label(
                RichText::new("No active outbound or established connections.")
                    .font(body(12.0))
                    .color(MUTED),
            );
            ui.add_space(8.0);
            if ghost_button_sized(ui, "OPEN NETWORK  ›", egui::vec2(150.0, 30.0)).clicked() {
                *go = Some(Tab::Network);
            }
            return;
        }
        let inner_w = w - 32.0;
        for (i, c) in rows.iter().enumerate() {
            let row_h = 40.0;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(inner_w, row_h), Sense::click());
            let pnt = ui.painter().clone();
            if resp.hovered() {
                pnt.rect_filled(rect, 4, SURFACE_ELEVATED);
            } else if i > 0 {
                pnt.line_segment(
                    [
                        Pos2::new(rect.left(), rect.top()),
                        Pos2::new(rect.right(), rect.top()),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
                );
            }
            let cy = rect.center().y;
            let base = rect.left();
            pnt.text(
                Pos2::new(base + 4.0, cy - 8.0),
                Align2::LEFT_CENTER,
                fit(&c.name, inner_w - 130.0, 13.0),
                nav(14.0),
                if c.suspicious { DANGER } else { TEXT },
            );
            pnt.text(
                Pos2::new(base + 4.0, cy + 9.0),
                Align2::LEFT_CENTER,
                fit(&format!("{}  ·  PID {}", c.remote, c.pid), inner_w - 130.0, 10.5),
                mono(10.0),
                if c.suspicious { DANGER } else { MUTED },
            );
            pnt.circle_filled(
                Pos2::new(base + inner_w - 74.0, cy),
                3.0,
                if c.suspicious { DANGER } else { GREEN },
            );
            pnt.text(
                Pos2::new(base + inner_w - 4.0, cy),
                Align2::RIGHT_CENTER,
                fit(&c.state, 64.0, 10.0),
                mono(10.0),
                if c.suspicious { DANGER } else { MUTED },
            );
            if resp.clicked() {
                *go = Some(Tab::Network);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        // guide link at bottom like the reference "READ THE GUIDE ›"
        let remainder = ui.available_height();
        if remainder > 34.0 {
            ui.add_space((remainder - 28.0).max(4.0));
            if link_button(ui, "VIEW FULL NETWORK  ›").clicked() {
                *go = Some(Tab::Network);
            }
        }
    });
}

#[allow(dead_code)]
fn _type_anchor(_: FontId) {}
