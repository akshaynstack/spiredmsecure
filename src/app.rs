use crate::install;
use crate::model::{Action, Snapshot, Tab};
use crate::telemetry;
use crate::theme::*;
use crate::tray;
use crate::updater;
use crate::views::{self, UiState};
use crate::widgets::*;
use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke,
    Ui, UiBuilder, ViewportCommand,
};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Toast {
    text: String,
    ok: bool,
    until: Instant,
}

enum InstallPhase {
    /// Normal app operation (already installed, or user chose portable mode).
    Ready,
    Running,
    /// Installed; the new copy is starting and this process is closing.
    Done,
    Failed(String),
}

pub struct SpiredmApp {
    tab: Tab,
    shared: Arc<Mutex<Snapshot>>,
    snapshot: Snapshot,
    ui_state: UiState,
    actions: Sender<Action>,
    notice_seen: u64,
    toast: Option<Toast>,
    settings_open: bool,
    dwm_applied: bool,
    update_state: Arc<Mutex<updater::UpdateState>>,
    update_check: updater::CheckHandle,
    update_seen_seq: u64,
    update_popup_open: bool,
    update_notified_version: Option<String>,
    manual_check_pending: bool,
    install_phase: InstallPhase,
    install_rx: Option<Receiver<Result<PathBuf, String>>>,
    tray_events: Option<Receiver<tray::TrayEvent>>,
    hidden_to_tray: bool,
    hide_cmd_sent: bool,
    tray_balloon_shown: bool,
    exiting: bool,
    confirm_uninstall: bool,
}

fn spawn_install_worker(ctx: &egui::Context) -> Receiver<Result<PathBuf, String>> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<PathBuf, String>>();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        // Let the install splash paint before doing the work.
        std::thread::sleep(Duration::from_millis(650));
        let result = install::install();
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}

impl SpiredmApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_hidden: bool) -> Self {
        crate::theme::setup(&cc.egui_ctx);
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let (tx, rx) = std::sync::mpsc::channel::<Action>();
        telemetry::spawn(cc.egui_ctx.clone(), shared.clone(), rx);
        let update_state = Arc::new(Mutex::new(updater::UpdateState::default()));
        let update_check = updater::spawn(cc.egui_ctx.clone(), update_state.clone());
        let (install_phase, install_rx) = if install::is_installed_running() {
            (InstallPhase::Ready, None)
        } else {
            (
                InstallPhase::Running,
                Some(spawn_install_worker(&cc.egui_ctx)),
            )
        };
        Self {
            tab: Tab::Overview,
            shared,
            snapshot: Snapshot::default(),
            ui_state: UiState::default(),
            actions: tx,
            notice_seen: 0,
            toast: None,
            settings_open: false,
            dwm_applied: false,
            update_state,
            update_check,
            update_seen_seq: 0,
            update_popup_open: false,
            update_notified_version: None,
            manual_check_pending: false,
            install_phase,
            install_rx,
            tray_events: None,
            hidden_to_tray: start_hidden,
            hide_cmd_sent: false,
            tray_balloon_shown: false,
            exiting: false,
            confirm_uninstall: false,
        }
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = true;
        self.hide_cmd_sent = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        ctx.request_repaint();
        if !self.tray_balloon_shown {
            self.tray_balloon_shown = true;
            tray::balloon(
                "SpiredmSecure is still protecting this PC",
                "It keeps running in the system tray. Right-click the tray icon to open it or exit completely.",
            );
        }
    }

    fn show_install_screen(&mut self, ui: &mut Ui) {
        enum UiAction {
            Retry,
            Skip,
        }
        let mut action: Option<UiAction> = None;
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG_BASE).inner_margin(Margin::same(0)))
            .show(ui, |ui| {
                let full = ui.max_rect();
                paint_background(ui, full);
                let w = 540.0_f32.min(full.width() - 64.0);
                let content = Rect::from_center_size(full.center(), egui::vec2(w, 410.0));
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(content)
                        .layout(Layout::top_down(Align::Center)),
                    |ui| {
                        ui.set_width(w);
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(68.0, 68.0), Sense::hover());
                        let p = ui.painter().clone();
                        p.rect_filled(r, 14.0, ACCENT);
                        p.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            "S",
                            display(44.0),
                            Color32::WHITE,
                        );
                        ui.add_space(18.0);
                        match &self.install_phase {
                            InstallPhase::Running => {
                                ui.label(
                                    RichText::new("INSTALLING SPIREDMSECURE")
                                        .font(display(34.0))
                                        .color(TEXT),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Setting up v{} on this PC — this only takes a moment.",
                                        updater::CURRENT_VERSION
                                    ))
                                    .font(nav(13.0))
                                    .color(MUTED),
                                );
                                ui.add_space(22.0);
                                let t = ui.input(|i| i.time) as f32;
                                let pct = 50.0 + 34.0 * (t * 2.4).sin();
                                bar(ui, w, 6.0, pct, ACCENT);
                                ui.add_space(20.0);
                                Frame::new()
                                    .fill(SURFACE)
                                    .stroke(Stroke::new(1.0, BORDER))
                                    .corner_radius(6)
                                    .inner_margin(Margin::symmetric(18, 14))
                                    .show(ui, |ui| {
                                        ui.set_min_width(w - 36.0);
                                        ui.spacing_mut().item_spacing.y = 9.0;
                                        for line in [
                                            "Copying application files to your user profile",
                                            "Creating Desktop and Start Menu shortcuts",
                                            "Registering with Add or remove programs",
                                            "Starting SpiredmSecure with Windows",
                                        ] {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                let (dot, _) = ui.allocate_exact_size(
                                                    egui::vec2(6.0, 6.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    dot.center(),
                                                    2.6,
                                                    ACCENT,
                                                );
                                                ui.label(
                                                    RichText::new(line)
                                                        .font(body(11.5))
                                                        .color(TEXT),
                                                );
                                            });
                                        }
                                    });
                                ui.add_space(16.0);
                                ui.label(
                                    RichText::new(
                                        "Installs for your Windows account only · no administrator rights needed",
                                    )
                                    .font(nav(11.5))
                                    .color(DIM),
                                );
                            }
                            InstallPhase::Done => {
                                ui.label(
                                    RichText::new("INSTALLED — STARTING…")
                                        .font(display(34.0))
                                        .color(TEXT),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Launching SpiredmSecure v{} from {}",
                                        updater::CURRENT_VERSION,
                                        install::install_dir().display()
                                    ))
                                    .font(body(12.0))
                                    .color(MUTED),
                                );
                            }
                            InstallPhase::Failed(err) => {
                                ui.label(
                                    RichText::new("INSTALLATION FAILED")
                                        .font(display(34.0))
                                        .color(TEXT),
                                );
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(err.clone())
                                        .font(body(12.0))
                                        .color(DANGER),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(
                                        "Retry the installation, or run SpiredmSecure directly without installing.",
                                    )
                                    .font(body(11.5))
                                    .color(MUTED),
                                );
                                ui.add_space(18.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    if primary_button_sized(
                                        ui,
                                        "RETRY INSTALL",
                                        egui::vec2(160.0, 36.0),
                                    )
                                    .clicked()
                                    {
                                        action = Some(UiAction::Retry);
                                    }
                                    if ghost_button_sized(
                                        ui,
                                        "RUN WITHOUT INSTALLING",
                                        egui::vec2(212.0, 36.0),
                                    )
                                    .clicked()
                                    {
                                        action = Some(UiAction::Skip);
                                    }
                                });
                            }
                            InstallPhase::Ready => {}
                        }
                    },
                );
            });
        match action {
            Some(UiAction::Retry) => {
                self.install_phase = InstallPhase::Running;
                self.install_rx = Some(spawn_install_worker(&ctx));
                ctx.request_repaint();
            }
            Some(UiAction::Skip) => {
                self.install_phase = InstallPhase::Ready;
                ctx.request_repaint();
            }
            None => {}
        }
    }

    fn toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            ok,
            until: Instant::now() + Duration::from_secs(5),
        });
    }

    fn send_action(&mut self, action: Action) {
        let _ = self.actions.send(action);
        match action {
            Action::ScanNow => self.toast("Scanning processes, sockets and persistence…", true),
            Action::Cleanup => self.toast("Running cleanup of known IOC artifacts…", true),
        }
    }
}

impl eframe::App for SpiredmApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        BG_VOID.to_normalized_gamma_f32()
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Tray icon clicks / menu commands.
        if let Some(rx) = &self.tray_events {
            while let Ok(event) = rx.try_recv() {
                match event {
                    tray::TrayEvent::Show => {
                        self.hidden_to_tray = false;
                        self.hide_cmd_sent = false;
                        tray::restore_window(ctx);
                    }
                    tray::TrayEvent::Exit => {
                        self.exiting = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                        ctx.request_repaint();
                    }
                }
            }
        }
        // Closing the window keeps SpiredmSecure running in the tray; the only
        // real exits are the tray "Exit" command, an update swap, or uninstall.
        if ctx.input(|i| i.viewport().close_requested()) {
            let installing = self
                .update_state
                .lock()
                .map(|u| u.installing)
                .unwrap_or(false);
            let install_done = matches!(self.install_phase, InstallPhase::Ready);
            if install_done && !(self.exiting || installing) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if !self.hidden_to_tray {
                    self.hide_to_tray(ctx);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Dark titlebar/window attributes on Windows.
        if !self.dwm_applied {
            self.dwm_applied = true;
            apply_window_style();
        }
        // First-run installation: copy to LocalAppData, create shortcuts and
        // relaunch from the installed location.
        let install_poll = self.install_rx.as_ref().map(|rx| rx.try_recv());
        match install_poll {
            Some(Ok(Ok(path))) => {
                self.install_rx = None;
                match install::spawn_installed(&path) {
                    Ok(()) => {
                        self.install_phase = InstallPhase::Done;
                        self.exiting = true;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        ui.ctx().request_repaint();
                    }
                    Err(e) => self.install_phase = InstallPhase::Failed(e),
                }
            }
            Some(Ok(Err(e))) => {
                self.install_rx = None;
                self.install_phase = InstallPhase::Failed(e);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.install_rx = None;
                self.install_phase =
                    InstallPhase::Failed("Installer stopped unexpectedly.".to_string());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        if !matches!(self.install_phase, InstallPhase::Ready) {
            self.show_install_screen(ui);
            ui.ctx().request_repaint_after(Duration::from_millis(60));
            return;
        }
        // Tray icon is created once the app is actually installed/running.
        if self.tray_events.is_none() {
            self.tray_events = Some(tray::spawn(ui.ctx().clone()));
        }
        // Started by the Windows startup entry ("--background"): eframe forces
        // the window visible after the first painted frame, so hide it again
        // straight away — the app lives in the tray until the user opens it.
        if self.hidden_to_tray && !self.hide_cmd_sent {
            self.hide_cmd_sent = true;
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
        }
        // Pull the latest snapshot only when a new sweep was published.
        if let Ok(guard) = self.shared.lock() {
            if guard.scan_count != self.snapshot.scan_count
                || (self.snapshot.updated == "--:--:--" && guard.updated != "--:--:--")
            {
                self.snapshot = guard.clone();
            }
        }
        // Surface worker notices (scan / cleanup results) as a toast.
        if let Some(notice) = &self.snapshot.notice {
            if notice.seq > self.notice_seen {
                self.notice_seen = notice.seq;
                let text = notice.text.clone();
                let ok = notice.ok;
                self.toast(text, ok);
            }
        }

        // Pull the latest updater state and react to completed checks.
        let upd = self
            .update_state
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        if upd.check_seq != self.update_seen_seq {
            self.update_seen_seq = upd.check_seq;
            if let Some(latest) = &upd.latest {
                if self.update_notified_version.as_deref() != Some(latest.as_str()) {
                    self.update_notified_version = Some(latest.clone());
                    self.update_popup_open = true;
                    self.toast(format!("Update available: v{latest}"), true);
                }
            } else if self.manual_check_pending {
                if let Some(err) = &upd.error {
                    self.toast(format!("Update check failed: {err}"), false);
                } else {
                    self.toast(
                        format!("You're on the latest version (v{})", updater::CURRENT_VERSION),
                        true,
                    );
                }
            }
            self.manual_check_pending = false;
        }

        // ---------------- Custom title bar / navigation ----------------
        let clean = self.snapshot.findings.is_empty();
        let finding_count = self.snapshot.findings.len();
        let mut hide_requested = false;
        let mut open_settings = false;
        let mut update_clicked = false;

        egui::Panel::top("title_bar")
            .exact_size(58.0)
            .frame(
                Frame::new()
                    .fill(BG_VOID)
                    .inner_margin(Margin::same(0))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| {
                let bar = ui.max_rect();

                let right_w = 334.0f32.min((bar.width() * 0.34).max(300.0));
                let left_rect = Rect::from_min_max(
                    Pos2::new(bar.left() + 16.0, bar.top()),
                    Pos2::new(bar.right() - right_w - 12.0, bar.bottom()),
                );
                let right_rect = Rect::from_min_max(
                    Pos2::new(bar.right() - right_w - 16.0, bar.top()),
                    Pos2::new(bar.right() - 16.0, bar.bottom()),
                );

                // ---- left cluster: logo, tabs, status pill, drag handle ----
                {
                    let mut left = ui.new_child(
                        UiBuilder::new()
                            .max_rect(left_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    left.spacing_mut().item_spacing.x = 3.0;
                    if logo(&mut left).clicked() {
                        self.tab = Tab::Overview;
                    }
                    left.add_space(14.0);
                    for t in Tab::ALL {
                        if tab_button(&mut left, t.label(), self.tab == t).clicked() {
                            self.tab = t;
                        }
                    }
                    left.add_space(10.0);
                    // protection status pill
                    let (pill_rect, _) = left.allocate_exact_size(
                        egui::vec2(108.0, 26.0),
                        Sense::hover(),
                    );
                    let p = left.painter().clone();
                    paint_glass(
                        &p,
                        pill_rect,
                        4,
                        if clean {
                            Color32::from_rgba_unmultiplied(72, 220, 128, 22)
                        } else {
                            Color32::from_rgba_unmultiplied(236, 28, 62, 38)
                        },
                        if clean {
                            Color32::from_rgba_unmultiplied(72, 220, 128, 80)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 90, 110, 120)
                        },
                        false,
                    );
                    let dot = Pos2::new(pill_rect.left() + 14.0, pill_rect.center().y);
                    p.circle_filled(dot, 3.4, if clean { GREEN } else { DANGER });
                    p.text(
                        Pos2::new(pill_rect.left() + 24.0, pill_rect.center().y),
                        Align2::LEFT_CENTER,
                        if clean { "PROTECTED" } else { "AT RISK" },
                        nav(12.5),
                        if clean { GREEN } else { DANGER },
                    );

                    // flexible drag area fills the remaining title-bar space
                    left.add_space(6.0);
                    let drag_w = left.available_width().max(8.0);
                    let (_, drag_resp) = left.allocate_exact_size(
                        egui::vec2(drag_w, 40.0),
                        Sense::click_and_drag(),
                    );
                    let drag_resp = drag_resp.on_hover_cursor(CursorIcon::Grab);
                    if drag_resp.drag_started() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        let maximized =
                            ui.input(|i| i.viewport().maximized).unwrap_or(false);
                        ui.ctx()
                            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    }
                }

                // ---- right cluster: traffic lights + utility buttons + stats ----
                {
                    let mut right = ui.new_child(
                        UiBuilder::new()
                            .max_rect(right_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    right.spacing_mut().item_spacing.x = 0.0;

                    let close = window_button(&mut right, WinBtn::Close)
                        .on_hover_text("Close to tray (still protecting)");
                    if close.clicked() {
                        hide_requested = true;
                    }
                    right.add_space(8.0);
                    let max_btn = window_button(&mut right, WinBtn::Maximize)
                        .on_hover_text("Maximize / Restore");
                    if max_btn.clicked() {
                        let maximized =
                            ui.input(|i| i.viewport().maximized).unwrap_or(false);
                        ui.ctx()
                            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    }
                    right.add_space(8.0);
                    let min_btn = window_button(&mut right, WinBtn::Minimize)
                        .on_hover_text("Minimize");
                    if min_btn.clicked() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                    }

                    right.add_space(16.0);
                    if icon_button(&mut right, Icon::Sliders, false)
                        .on_hover_text("Settings")
                        .clicked()
                    {
                        open_settings = true;
                    }
                    right.add_space(6.0);
                    if icon_button(&mut right, Icon::Shield, true)
                        .on_hover_text("Scan now")
                        .clicked()
                    {
                        let _ = self.actions.send(Action::ScanNow);
                        self.toast(
                            "Scanning processes, sockets and persistence…",
                            true,
                        );
                    }

                    right.add_space(6.0);
                    let has_update = upd.has_update();
                    let update_tip = if let Some(latest) = &upd.latest {
                        format!("Update available: v{latest} — click to install")
                    } else if upd.checking {
                        "Checking for updates…".to_string()
                    } else {
                        format!("Check for updates (v{})", updater::CURRENT_VERSION)
                    };
                    let update_resp = icon_button(&mut right, Icon::Download, has_update)
                        .on_hover_text(update_tip);
                    if has_update {
                        // crimson notification dot on the update icon
                        let c = Pos2::new(
                            update_resp.rect.right() - 4.5,
                            update_resp.rect.top() + 4.5,
                        );
                        let rp = right.painter().clone();
                        rp.circle_filled(c, 4.2, BG_VOID);
                        rp.circle_filled(c, 3.0, ACCENT);
                    }
                    if update_resp.clicked() {
                        update_clicked = true;
                    }

                    right.add_space(16.0);
                    // compact guard status text
                    ui_vertical_status(
                        &mut right,
                        &format!("{finding_count} threat{}", if finding_count == 1 { "" } else { "s" }),
                        if clean { "protected" } else { "at risk" },
                        if clean { MUTED } else { DANGER },
                    );
                }
            });

        if open_settings {
            self.settings_open = true;
        }
        if update_clicked {
            if upd.has_update() && !upd.installing {
                self.update_popup_open = true;
            } else if upd.checking {
                self.toast("Checking for updates…", true);
            } else if !upd.installing {
                self.manual_check_pending = true;
                self.update_check.check_now();
                self.toast("Checking for updates…", true);
            }
        }
        if hide_requested {
            self.hide_to_tray(ui.ctx());
        }

        // ---------------- Main content: left workspace + right sidebar ----------------
        let tab = &mut self.tab;
        let snapshot = &self.snapshot;
        let ui_state = &mut self.ui_state;
        let mut clicked_action: Option<Action> = None;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG_BASE).inner_margin(Margin::same(0)))
            .show(ui, |ui| {
                let full = ui.max_rect();
                paint_background(ui, full);

                let side_w = 364.0f32.min((full.width() * 0.34).max(300.0));
                let divider_x = full.right() - side_w;
                let left_w = (divider_x - full.left() - 36.0).max(320.0);
                let side_inner_w = (side_w - 34.0).max(220.0);

                // sidebar divider
                ui.painter().line_segment(
                    [
                        Pos2::new(divider_x, full.top()),
                        Pos2::new(divider_x, full.bottom()),
                    ],
                    Stroke::new(1.0, BORDER),
                );

                let mut go: Option<Tab> = None;

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                    ui.add_space(18.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, (full.height() - 12.0).max(100.0)),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left_w);
                            ui.add_space(16.0);
                            match *tab {
                                Tab::Overview => {
                                    egui::ScrollArea::vertical()
                                        .id_salt("overview_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            views::overview::show(
                                                ui,
                                                snapshot,
                                                &mut go,
                                                &mut clicked_action,
                                            );
                                        });
                                }
                                Tab::Processes => {
                                    views::processes::show(ui, snapshot, ui_state);
                                }
                                Tab::Network => {
                                    views::network::show(ui, snapshot, ui_state);
                                }
                                Tab::Persistence => {
                                    views::persistence::show(ui, snapshot, ui_state);
                                }
                                Tab::Logs => {
                                    views::logs::show(ui, snapshot);
                                }
                            }
                        },
                    );

                    ui.add_space(34.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(side_inner_w, (full.height() - 12.0).max(100.0)),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(side_inner_w);
                            egui::ScrollArea::vertical()
                                .id_salt("sidebar_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add_space(16.0);
                                    views::sidebar::show(ui, snapshot, &mut clicked_action);
                                    ui.add_space(16.0);
                                });
                        },
                    );
                });

                if let Some(t) = go {
                    *tab = t;
                }
            });

        if let Some(action) = clicked_action.take() {
            self.send_action(action);
        }

        // ---------------- Floating toast ----------------
        if let Some(toast) = &self.toast {
            if Instant::now() >= toast.until {
                self.toast = None;
            }
        }
        if let Some(toast) = &self.toast {
            let ctx = ui.ctx().clone();
            let text = toast.text.clone();
            let ok = toast.ok;
            egui::Area::new(egui::Id::unique("glass_toast_v2"))
                .order(egui::Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, [-24.0, -22.0])
                .interactable(false)
                .show(&ctx, |ui| {
                    let w = (text.chars().count() as f32 * 6.5 + 78.0).clamp(280.0, 560.0);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 46.0), Sense::hover());
                    let p = ui.painter().clone();
                    paint_glass(
                        &p,
                        rect,
                        6,
                        Color32::from_rgb(20, 20, 24),
                        if ok {
                            Color32::from_rgb(60, 140, 96)
                        } else {
                            Color32::from_rgb(170, 40, 60)
                        },
                        false,
                    );
                    let icon_c = Pos2::new(rect.left() + 25.0, rect.center().y);
                    p.circle_filled(
                        icon_c,
                        12.0,
                        if ok {
                            Color32::from_rgba_unmultiplied(72, 220, 128, 70)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 59, 84, 80)
                        },
                    );
                    draw_icon(
                        &p,
                        icon_c,
                        6.0,
                        if ok { Icon::Check } else { Icon::Activity },
                        if ok { GREEN } else { ACCENT_SOFT },
                    );
                    p.text(
                        Pos2::new(rect.left() + 46.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        fit(&text, w - 62.0, 12.0),
                        body(12.0),
                        TEXT,
                    );
                });
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // ---------------- Settings / info modal ----------------
        if self.settings_open {
            let mut open = true;
            let ctx = ui.ctx().clone();
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                open = false;
            }
            let mut close_modal = false;
            let mut modal_check = false;
            let mut modal_show_update = false;
            let mut uninstall_clicked = false;
            let mut confirm_remove = false;
            let mut cancel_remove = false;
            let confirm_open = self.confirm_uninstall;
            let snapshot = &self.snapshot;
            let mut modal_action: Option<Action> = None;
            egui::Window::new("SpiredmSecure")
                .id(egui::Id::unique("spiredm_settings_modal"))
                .collapsible(false)
                .resizable(false)
                .title_bar(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(
                    Frame::new()
                        .fill(SURFACE)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(8)
                        .inner_margin(Margin::same(22)),
                )
                .show(&ctx, |ui| {
                    ui.set_width(420.0);
                    ui.horizontal(|ui| {
                        icon_badge(ui, 34.0, "S");
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new("SPIREDMSECURE").font(display(23.0)).color(TEXT));
                            ui.label(
                                RichText::new(format!(
                                    "Real-time guard · v{}",
                                    updater::CURRENT_VERSION
                                ))
                                .font(nav(12.0))
                                .color(MUTED),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "Monitors processes, GPU/CPU/RAM, network sockets and persistence (Run keys, Startup folders, scheduled tasks) against known IOCs.",
                        )
                        .font(body(11.5))
                        .color(MUTED),
                    );
                    ui.add_space(12.0);
                    ui.label(RichText::new("ACTIVE IOCs WATCHED").font(nav(12.5)).color(MUTED));
                    ui.add_space(4.0);
                    for line in [
                        "RegAsm.exe LOLBin  (#system32 / missing DLL)",
                        "C2 endpoint  130.12.183.48",
                        "Folders  ODIx · ODMy · ODI5 · OneDriveCloud · DiagnosisSync",
                        "Run key  NodeCacheValidator → validate.vbs",
                        "Fake Startup  Updater.exe",
                        "Masquerading task files  (ODIx / ODMy / ODI5 / BitLocker …)",
                    ] {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (r, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 2.6, ACCENT);
                            ui.label(RichText::new(line).font(body(11.0)).color(TEXT));
                        });
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if primary_button_sized(ui, "SCAN NOW", egui::vec2(132.0, 34.0)).clicked() {
                            modal_action = Some(Action::ScanNow);
                        }
                        if ghost_button_sized(ui, "RUN CLEANUP", egui::vec2(148.0, 34.0)).clicked() {
                            modal_action = Some(Action::Cleanup);
                        }
                        right_aligned(ui, 34.0, |ui| {
                            if ghost_button_sized(ui, "DISMISS", egui::vec2(96.0, 34.0)).clicked() {
                                close_modal = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new(format!("version v{}", updater::CURRENT_VERSION))
                                .font(nav(11.5))
                                .color(DIM),
                        );
                        right_aligned(ui, 24.0, |ui| {
                            if let Some(latest) = &upd.latest {
                                if link_button(ui, &format!("UPDATE v{latest} AVAILABLE  ›"))
                                    .clicked()
                                {
                                    modal_show_update = true;
                                }
                            } else if upd.checking {
                                ui.label(
                                    RichText::new("CHECKING FOR UPDATES…")
                                        .font(nav(11.5))
                                        .color(MUTED),
                                );
                            } else if link_button(ui, "CHECK FOR UPDATES  ›").clicked() {
                                modal_check = true;
                            }
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!(
                            "{} processes · {} sockets · {} persistence entries · sweep #{}",
                            snapshot.process_count,
                            snapshot.connection_count,
                            snapshot.persistence_count,
                            snapshot.scan_count
                        ))
                        .font(nav(11.5))
                        .color(DIM),
                    );
                    ui.add_space(8.0);
                    let installed_line = if std::env::var_os("SPIREDMSECURE_PORTABLE").is_some() {
                        "Running in portable mode (not installed)".to_string()
                    } else {
                        format!("Installed at {}", install::install_dir().display())
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new(installed_line).font(nav(11.5)).color(DIM));
                        right_aligned(ui, 24.0, |ui| {
                            if link_button(ui, "UNINSTALL  ›").clicked() {
                                uninstall_clicked = true;
                            }
                        });
                    });
                    if confirm_open {
                        ui.add_space(8.0);
                        Frame::new()
                            .fill(MAROON_DEEP)
                            .stroke(Stroke::new(1.0, ACCENT_DIM))
                            .corner_radius(4)
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    RichText::new("REMOVE SPIREDMSECURE FROM THIS PC?")
                                        .font(nav(12.5))
                                        .color(TEXT),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(
                                        "Removes the app, shortcuts, startup entry and tray protection.",
                                    )
                                    .font(body(11.0))
                                    .color(MUTED),
                                );
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if primary_button_sized(ui, "REMOVE", egui::vec2(96.0, 30.0))
                                        .clicked()
                                    {
                                        confirm_remove = true;
                                    }
                                    if ghost_button_sized(ui, "CANCEL", egui::vec2(92.0, 30.0))
                                        .clicked()
                                    {
                                        cancel_remove = true;
                                    }
                                });
                            });
                    }
                });
            self.settings_open = open && !close_modal;
            if uninstall_clicked {
                self.confirm_uninstall = true;
            }
            if cancel_remove {
                self.confirm_uninstall = false;
            }
            if confirm_remove {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--uninstall").spawn();
                }
                self.exiting = true;
                self.settings_open = false;
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            if !self.settings_open {
                self.confirm_uninstall = false;
            }
            if let Some(action) = modal_action {
                self.send_action(action);
            }
            if modal_check {
                self.manual_check_pending = true;
                self.update_check.check_now();
                self.toast("Checking for updates…", true);
            }
            if modal_show_update {
                self.settings_open = false;
                self.update_popup_open = true;
            }
        }

        // ---------------- Update available popup ----------------
        if self.update_popup_open {
            if let Some(latest) = upd.latest.clone() {
                let ctx = ui.ctx().clone();
                let mut open = true;
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && upd.progress.is_none() {
                    open = false;
                }
                let mut later = false;
                let mut install = false;
                let notes: String = upd.notes.chars().take(420).collect();
                egui::Window::new("SpiredmSecure Update")
                    .id(egui::Id::unique("spiredm_update_popup"))
                    .collapsible(false)
                    .resizable(false)
                    .title_bar(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .frame(
                        Frame::new()
                            .fill(SURFACE)
                            .stroke(Stroke::new(1.0, BORDER))
                            .corner_radius(8)
                            .inner_margin(Margin::same(22)),
                    )
                    .show(&ctx, |ui| {
                        ui.set_width(430.0);
                        ui.horizontal(|ui| {
                            icon_badge(ui, 36.0, "S");
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(
                                    RichText::new("UPDATE AVAILABLE").font(display(24.0)).color(TEXT),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(
                                        RichText::new(format!(
                                            "v{}",
                                            updater::CURRENT_VERSION
                                        ))
                                        .font(nav(12.5))
                                        .color(MUTED),
                                    );
                                    ui.label(
                                        RichText::new("›").font(nav(12.5)).color(MUTED),
                                    );
                                    ui.label(
                                        RichText::new(format!("v{latest}"))
                                            .font(nav(12.5))
                                            .color(ACCENT_SOFT),
                                    );
                                });
                            });
                        });
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "A new version of SpiredmSecure has been published on GitHub. Update now to download it, replace this app and restart automatically.",
                            )
                            .font(body(11.5))
                            .color(MUTED),
                        );
                        if !notes.is_empty() {
                            ui.add_space(10.0);
                            Frame::new()
                                .fill(BG_VOID)
                                .stroke(Stroke::new(1.0, BORDER_SOFT))
                                .corner_radius(4)
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.label(
                                        RichText::new("WHAT'S NEW").font(nav(11.5)).color(DIM),
                                    );
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(notes.clone())
                                            .font(body(11.0))
                                            .color(TEXT),
                                    );
                                });
                        }
                        if let Some(p) = upd.progress {
                            ui.add_space(12.0);
                            if upd.installing {
                                ui.label(
                                    RichText::new("INSTALLING UPDATE — RESTARTING…")
                                        .font(nav(12.5))
                                        .color(ACCENT_SOFT),
                                );
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("DOWNLOADING UPDATE")
                                            .font(nav(12.5))
                                            .color(TEXT),
                                    );
                                    right_aligned(ui, 18.0, |ui| {
                                        ui.label(
                                            RichText::new(format!("{:.0}%", p * 100.0))
                                                .font(mono(11.5))
                                                .color(MUTED),
                                        );
                                    });
                                });
                                ui.add_space(4.0);
                                let w = ui.available_width();
                                bar(ui, w, 6.0, p * 100.0, ACCENT);
                            }
                        }
                        if let Some(err) = &upd.error {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(format!("Update failed: {err}"))
                                    .font(body(11.0))
                                    .color(DANGER),
                            );
                        }
                        ui.add_space(14.0);
                        if upd.progress.is_some() {
                            ui.label(
                                RichText::new(
                                    "Please keep the app open — it will restart by itself.",
                                )
                                .font(nav(11.5))
                                .color(DIM),
                            );
                        } else {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let label = if upd.error.is_some() {
                                    "RETRY UPDATE"
                                } else {
                                    "UPDATE & RESTART"
                                };
                                if primary_button_sized(ui, label, egui::vec2(176.0, 36.0))
                                    .clicked()
                                {
                                    install = true;
                                }
                                if ghost_button_sized(ui, "LATER", egui::vec2(92.0, 36.0))
                                    .clicked()
                                {
                                    later = true;
                                }
                            });
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!(
                                "Release source: github.com/{}",
                                updater::REPO
                            ))
                            .font(nav(11.0))
                            .color(DIM),
                        );
                    });
                if install {
                    updater::start_update(ctx.clone(), self.update_state.clone());
                    self.toast(format!("Downloading v{latest} update…"), true);
                }
                if later || !open {
                    self.update_popup_open = false;
                }
            } else {
                self.update_popup_open = false;
            }
        }

        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
}

/// Applies Windows 11 DWM corner rounding + dark mode to the undecorated window.
fn apply_window_style() {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    unsafe {
        let title: Vec<u16> = "SpiredmSecure\0".encode_utf16().collect();
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return;
        }
        // DWMWA_USE_IMMERSIVE_DARK_MODE = 20
        let dark: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            20,
            &dark as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

fn ui_vertical_status(ui: &mut Ui, top: &str, bottom: &str, bottom_color: Color32) {
    ui.allocate_ui_with_layout(
        egui::vec2(96.0, 36.0),
        Layout::top_down(Align::Max),
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                RichText::new(top)
                    .font(nav(13.0))
                    .color(TEXT),
            );
            ui.label(
                RichText::new(bottom)
                    .font(nav(12.0))
                    .color(bottom_color),
            );
        },
    );
}

fn logo(ui: &mut Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter().clone();
    paint_glass(&p, rect, 5, ACCENT, ACCENT, false);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "S",
        display(20.0),
        Color32::WHITE,
    );
    resp
}

