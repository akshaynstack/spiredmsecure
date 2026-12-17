use crate::model::Snapshot;
use crate::theme::*;
use crate::views::UiState;
use crate::widgets::*;
use egui::{Align, Layout, RichText, ScrollArea, Ui};

const ROW_H: f32 = 30.0;

pub fn show(ui: &mut Ui, snap: &Snapshot, st: &mut UiState) {
    let suspicious_count = snap.persistence.iter().filter(|p| p.suspicious).count();

    ui.horizontal(|ui| {
        ui.label(RichText::new("PERSISTENCE").font(display(32.0)).color(TEXT));
        ui.add_space(4.0);
        pill(
            ui,
            &format!("{} ENTRIES", snap.persistence_count),
            ACCENT,
            accent_bg(),
        );
        if suspicious_count > 0 {
            pill(
                ui,
                &format!("{suspicious_count} SUSPICIOUS"),
                DANGER,
                accent_bg(),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.pers_search)
                    .hint_text("Search name, command or source…")
                    .desired_width(250.0),
            );
            if toggle(ui, "SUSPICIOUS ONLY", st.pers_only_suspicious).clicked() {
                st.pers_only_suspicious = !st.pers_only_suspicious;
            }
        });
    });
    ui.add_space(10.0);

    let q = st.pers_search.trim().to_ascii_lowercase();
    let rows: Vec<_> = snap
        .persistence
        .iter()
        .filter(|p| {
            if st.pers_only_suspicious && !p.suspicious {
                return false;
            }
            q.is_empty()
                || p.name.to_ascii_lowercase().contains(&q)
                || p.command.to_ascii_lowercase().contains(&q)
                || p.source.to_ascii_lowercase().contains(&q)
                || p.kind.to_ascii_lowercase().contains(&q)
        })
        .collect();

    let table_h = (ui.available_height() - 8.0).max(220.0);

    card(ui, |ui| {
        let w = ui.available_width();
        let x_kind = 78.0f32;
        let x_source = 78.0f32 + 196.0;
        let x_cmd = 78.0f32 + 196.0 + 226.0;
        let cmd_w = (w - x_cmd - 10.0).max(140.0);

        table_header(ui, 26.0, |p, rect| {
            let base = rect.left();
            paint_cell(p, base + 10.0, rect, "KIND", body(10.5), MUTED, false);
            paint_cell(p, base + x_kind, rect, "NAME", body(10.5), MUTED, false);
            paint_cell(p, base + x_source, rect, "SOURCE", body(10.5), MUTED, false);
            paint_cell(p, base + x_cmd, rect, "COMMAND", body(10.5), MUTED, false);
        });

        if rows.is_empty() {
            ui.add_space(16.0);
            ui.label(
                RichText::new(
                    "No persistence entries match the current filter. Run keys, Startup folders and known task IOCs are monitored.",
                )
                .font(body(12.5))
                .color(MUTED),
            );
            return;
        }

        ScrollArea::vertical()
            .id_salt("pers_table")
            .max_height(table_h)
            .auto_shrink([false, false])
            .show_rows(ui, ROW_H, rows.len(), |ui, range| {
                for i in range {
                    let item = rows[i];
                    let (rect, resp, p) = row_frame(ui, ROW_H, false, item.suspicious);
                    let base = rect.left();
                    let kind_color = if item.suspicious { DANGER } else { INFO };
                    paint_cell(
                        &p,
                        base + 10.0,
                        rect,
                        &fit(&item.kind, 62.0, 10.0),
                        mono(10.0),
                        kind_color,
                        false,
                    );
                    paint_cell(
                        &p,
                        base + x_kind,
                        rect,
                        &fit(&item.name, 186.0, 12.0),
                        body(12.0),
                        if item.suspicious { DANGER } else { TEXT },
                        false,
                    );
                    paint_cell(
                        &p,
                        base + x_source,
                        rect,
                        &fit(&item.source, 216.0, 10.0),
                        mono(10.0),
                        MUTED,
                        false,
                    );
                    let cmd_color = if item.suspicious { DANGER } else { MUTED };
                    let cmd_text = if item.suspicious && !item.reason.is_empty() {
                        format!("{}  —  {}", item.reason, item.command)
                    } else {
                        item.command.clone()
                    };
                    paint_cell(
                        &p,
                        base + x_cmd,
                        rect,
                        &fit(&cmd_text, cmd_w, 10.5),
                        mono(10.5),
                        cmd_color,
                        false,
                    );
                    if let Some(full) = Some(&item.command) {
                        resp.on_hover_text(full);
                    }
                }
            });
    });
}
