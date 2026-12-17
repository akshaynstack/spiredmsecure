use crate::model::{ProcessInfo, Snapshot};
use crate::theme::*;
use crate::views::{ProcFilter, UiState};
use crate::widgets::*;
use egui::{Align, Color32, Layout, RichText, ScrollArea, Sense, Ui};
use std::collections::HashSet;

const ROW_H: f32 = 30.0;

pub fn show(ui: &mut Ui, snap: &Snapshot, st: &mut UiState) {
    let net_pids: HashSet<u32> = snap.connections.iter().map(|c| c.pid).collect();

    // Header row
    ui.horizontal(|ui| {
        ui.label(RichText::new("PROCESSES").font(display(32.0)).color(TEXT));
        ui.add_space(4.0);
        pill(
            ui,
            &format!("{} LIVE", snap.process_count),
            ACCENT,
            accent_bg(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.proc_search)
                    .hint_text("Search name, PID or path…")
                    .desired_width(240.0),
            );
            ui.add_space(4.0);
            if toggle(ui, "NETWORK", st.proc_filter == ProcFilter::Network).clicked() {
                st.proc_filter = ProcFilter::Network;
            }
            if toggle(ui, "SUSPICIOUS", st.proc_filter == ProcFilter::Suspicious).clicked() {
                st.proc_filter = ProcFilter::Suspicious;
            }
            if toggle(ui, "ALL", st.proc_filter == ProcFilter::All).clicked() {
                st.proc_filter = ProcFilter::All;
            }
        });
    });
    ui.add_space(10.0);

    let q = st.proc_search.trim().to_ascii_lowercase();
    let rows: Vec<&ProcessInfo> = snap
        .processes
        .iter()
        .filter(|p| {
            let pass_filter = match st.proc_filter {
                ProcFilter::All => true,
                ProcFilter::Suspicious => p.suspicious,
                ProcFilter::Network => net_pids.contains(&p.pid),
            };
            if !pass_filter {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            p.name.to_ascii_lowercase().contains(&q)
                || p.pid.to_string().contains(&q)
                || p.exe.to_ascii_lowercase().contains(&q)
        })
        .collect();

    let selected = st.selected_pid.and_then(|pid| snap.processes.iter().find(|p| p.pid == pid));
    let detail_h = if selected.is_some() { 138.0 } else { 0.0 };
    let table_h = (ui.available_height() - detail_h - 20.0).max(200.0);

    card(ui, |ui| {
        let w = ui.available_width();
        let x_pid_r = 282.0f32;
        let x_cpu_r = 344.0f32;
        let x_gpu_r = 406.0f32;
        let x_ram_r = 492.0f32;
        let x_path = 504.0f32;
        let path_w = (w - x_path - 8.0).max(80.0);

        table_header(ui, 26.0, |p, rect| {
            let base = rect.left();
            paint_cell(p, base + 10.0, rect, "PROCESS", body(10.5), MUTED, false);
            paint_cell(p, base + x_pid_r, rect, "PID", body(10.5), MUTED, true);
            paint_cell(p, base + x_cpu_r, rect, "CPU", body(10.5), MUTED, true);
            paint_cell(p, base + x_gpu_r, rect, "GPU", body(10.5), MUTED, true);
            paint_cell(p, base + x_ram_r, rect, "RAM", body(10.5), MUTED, true);
            paint_cell(p, base + x_path, rect, "PATH / REASON", body(10.5), MUTED, false);
        });

        if rows.is_empty() {
            ui.add_space(16.0);
            ui.label(
                RichText::new("No processes match the current filter.")
                    .font(body(12.5))
                    .color(MUTED),
            );
            ui.add_space(16.0);
            return;
        }

        ScrollArea::vertical()
            .id_salt("proc_table")
            .max_height(table_h)
            .auto_shrink([false, false])
            .show_rows(ui, ROW_H, rows.len(), |ui, range| {
                for i in range {
                    let p = rows[i];
                    let is_sel = st.selected_pid == Some(p.pid);
                    let (rect, resp, painter) = row_frame(ui, ROW_H, is_sel, p.suspicious);
                    let base = rect.left();
                    let name_color = if p.suspicious { DANGER } else { TEXT };
                    paint_cell(
                        &painter,
                        base + 10.0,
                        rect,
                        &fit(&p.name, 204.0, 12.5),
                        body(12.5),
                        name_color,
                        false,
                    );
                    paint_cell(
                        &painter,
                        base + x_pid_r,
                        rect,
                        &format!("{}", p.pid),
                        mono(11.0),
                        MUTED,
                        true,
                    );
                    paint_cell(
                        &painter,
                        base + x_cpu_r,
                        rect,
                        &format!("{:.1}%", p.cpu),
                        mono(11.0),
                        if p.cpu > 20.0 { ACCENT } else { TEXT },
                        true,
                    );
                    let gpu_txt = if snap.gpu_available {
                        format!("{:.1}%", p.gpu)
                    } else {
                        "—".to_string()
                    };
                    paint_cell(
                        &painter,
                        base + x_gpu_r,
                        rect,
                        &gpu_txt,
                        mono(11.0),
                        if p.gpu > 20.0 { INFO } else { MUTED },
                        true,
                    );
                    paint_cell(
                        &painter,
                        base + x_ram_r,
                        rect,
                        &format_bytes(p.memory),
                        mono(11.0),
                        TEXT,
                        true,
                    );
                    let (path_txt, path_color) = if p.suspicious && !p.reason.is_empty() {
                        (fit(&p.reason, path_w, 11.0), DANGER)
                    } else {
                        let exe = if p.exe.is_empty() { &p.cmd } else { &p.exe };
                        (fit(exe, path_w, 11.0), MUTED)
                    };
                    paint_cell(
                        &painter,
                        base + x_path,
                        rect,
                        &path_txt,
                        mono(10.5),
                        path_color,
                        false,
                    );
                    if resp.clicked() {
                        st.selected_pid = if is_sel { None } else { Some(p.pid) };
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
            });
    });

    if let Some(p) = selected {
        ui.add_space(10.0);
        detail_card(ui, p, snap);
    }
}

fn detail_card(ui: &mut Ui, p: &ProcessInfo, snap: &Snapshot) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&p.name)
                    .font(display(18.0))
                    .color(if p.suspicious { DANGER } else { TEXT }),
            );
            pill(
                ui,
                &format!("PID {}", p.pid),
                MUTED,
                Color32::from_rgba_unmultiplied(255, 255, 255, 12),
            );
            if let Some(sev) = p.severity {
                pill(ui, sev.label(), Color32::BLACK, sev_color(sev));
            } else {
                pill(ui, "NO RULE MATCH", ACCENT, accent_bg());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let conns = snap.connections.iter().filter(|c| c.pid == p.pid).count();
                ui.label(
                    RichText::new(format!(
                        "CPU {:.1}%  ·  GPU {:.1}%  ·  RAM {}  ·  {conns} socket(s)",
                        p.cpu, p.gpu, format_bytes(p.memory)
                    ))
                    .font(mono(10.5))
                    .color(MUTED),
                );
            });
        });
        ui.add_space(4.0);
        if p.suspicious && !p.reason.is_empty() {
            ui.label(
                RichText::new(format!("⚠  {}", p.reason))
                    .font(body(12.0))
                    .color(DANGER),
            );
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(56.0, 16.0), Sense::hover());
            ui.painter()
                .text(r.left_center(), egui::Align2::LEFT_CENTER, "PATH", body(10.0), MUTED);
            ui.label(
                RichText::new(if p.exe.is_empty() { "—" } else { &p.exe })
                    .font(mono(10.5))
                    .color(TEXT),
            );
        });
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(56.0, 16.0), Sense::hover());
            ui.painter()
                .text(r.left_center(), egui::Align2::LEFT_CENTER, "CMD", body(10.0), MUTED);
            let cmd = if p.cmd.is_empty() { "—" } else { &p.cmd };
            ui.label(
                RichText::new(fit(cmd, ui.available_width() - 4.0, 10.5))
                    .font(mono(10.5))
                    .color(MUTED),
            );
        });
        if let Some(ppid) = p.ppid {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(56.0, 16.0), Sense::hover());
                ui.painter().text(
                    r.left_center(),
                    egui::Align2::LEFT_CENTER,
                    "PARENT",
                    body(10.0),
                    MUTED,
                );
                let parent_name = snap
                    .processes
                    .iter()
                    .find(|x| x.pid == ppid)
                    .map(|x| x.name.as_str())
                    .unwrap_or("unknown / exited");
                ui.label(
                    RichText::new(format!("{parent_name}  (PID {ppid})"))
                        .font(mono(10.5))
                        .color(MUTED),
                );
            });
        }
    });
}
