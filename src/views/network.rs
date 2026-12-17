use crate::model::Snapshot;
use crate::theme::*;
use crate::views::UiState;
use crate::widgets::*;
use egui::{Align, Layout, RichText, ScrollArea, Ui};

const ROW_H: f32 = 30.0;

pub fn show(ui: &mut Ui, snap: &Snapshot, st: &mut UiState) {
    let suspicious_count = snap.connections.iter().filter(|c| c.suspicious).count();

    ui.horizontal(|ui| {
        ui.label(RichText::new("NETWORK").font(display(32.0)).color(TEXT));
        ui.add_space(4.0);
        pill(
            ui,
            &format!("{} SOCKETS", snap.connection_count),
            ACCENT,
            accent_bg(),
        );
        if suspicious_count > 0 {
            pill(
                ui,
                &format!("{suspicious_count} C2 HIT(S)"),
                DANGER,
                accent_bg(),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.net_search)
                    .hint_text("Search process, IP or port…")
                    .desired_width(260.0),
            );
        });
    });
    ui.add_space(10.0);

    let q = st.net_search.trim().to_ascii_lowercase();
    let rows: Vec<_> = snap
        .connections
        .iter()
        .filter(|c| {
            q.is_empty()
                || c.name.to_ascii_lowercase().contains(&q)
                || c.remote.to_ascii_lowercase().contains(&q)
                || c.local.to_ascii_lowercase().contains(&q)
                || c.pid.to_string().contains(&q)
        })
        .collect();

    let table_h = (ui.available_height() - 8.0).max(220.0);

    card(ui, |ui| {
        let w = ui.available_width();
        let x_proto = 206.0f32;
        let x_local = 262.0f32;
        let x_remote = 448.0f32;
        let x_state_r = 726.0f32;
        let x_pid_r = w - 10.0;

        table_header(ui, 26.0, |p, rect| {
            let base = rect.left();
            paint_cell(p, base + 10.0, rect, "PROCESS", body(10.5), MUTED, false);
            paint_cell(p, base + x_proto, rect, "PROTO", body(10.5), MUTED, false);
            paint_cell(p, base + x_local, rect, "LOCAL", body(10.5), MUTED, false);
            paint_cell(p, base + x_remote, rect, "REMOTE", body(10.5), MUTED, false);
            paint_cell(p, base + x_state_r, rect, "STATE", body(10.5), MUTED, true);
            paint_cell(p, base + x_pid_r, rect, "PID", body(10.5), MUTED, true);
        });

        if rows.is_empty() {
            ui.add_space(16.0);
            ui.label(
                RichText::new("No connections match your search.")
                    .font(body(12.5))
                    .color(MUTED),
            );
            return;
        }

        ScrollArea::vertical()
            .id_salt("net_table")
            .max_height(table_h)
            .auto_shrink([false, false])
            .show_rows(ui, ROW_H, rows.len(), |ui, range| {
                for i in range {
                    let c = rows[i];
                    let (rect, _resp, p) = row_frame(ui, ROW_H, false, c.suspicious);
                    let base = rect.left();
                    let name_color = if c.suspicious { DANGER } else { TEXT };
                    paint_cell(
                        &p,
                        base + 10.0,
                        rect,
                        &fit(&c.name, 186.0, 12.5),
                        body(12.5),
                        name_color,
                        false,
                    );
                    paint_cell(&p, base + x_proto, rect, c.proto, mono(10.5), MUTED, false);
                    paint_cell(
                        &p,
                        base + x_local,
                        rect,
                        &fit(&c.local, 176.0, 11.0),
                        mono(11.0),
                        MUTED,
                        false,
                    );
                    paint_cell(
                        &p,
                        base + x_remote,
                        rect,
                        &fit(&c.remote, 176.0, 11.0),
                        mono(11.0),
                        if c.suspicious { DANGER } else { ACCENT_SOFT },
                        false,
                    );
                    let state_color = if c.suspicious {
                        DANGER
                    } else if c.state == "ESTABLISHED" {
                        ACCENT_DIM
                    } else {
                        MUTED
                    };
                    paint_cell(
                        &p,
                        base + x_state_r,
                        rect,
                        &fit(&c.state, 96.0, 10.0),
                        mono(10.0),
                        state_color,
                        true,
                    );
                    paint_cell(
                        &p,
                        base + x_pid_r,
                        rect,
                        &format!("{}", c.pid),
                        mono(11.0),
                        MUTED,
                        true,
                    );
                }
            });
    });
}
