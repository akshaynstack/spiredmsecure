use crate::model::Severity;
use crate::theme::*;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Margin, Painter, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui,
};

// ---------------------------------------------------------------------------
// Surfaces & color helpers
// ---------------------------------------------------------------------------
pub fn accent_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(236, 28, 62, 34)
}

pub fn accent_bg_strong() -> Color32 {
    Color32::from_rgba_unmultiplied(236, 28, 62, 66)
}

pub fn green_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(72, 220, 128, 28)
}

pub fn white_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 16)
}

pub fn warning_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 176, 32, 28)
}

pub fn info_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(96, 190, 255, 28)
}

pub fn sev_color(sev: Severity) -> Color32 {
    match sev {
        Severity::Critical => DANGER,
        Severity::High => Color32::from_rgb(255, 128, 72),
        Severity::Medium => WARNING,
        Severity::Low => INFO,
        Severity::Info => MUTED,
    }
}

// ---------------------------------------------------------------------------
// Flat painting primitives (kept under the same names used across views)
// ---------------------------------------------------------------------------
pub fn paint_shadow(_p: &Painter, _rect: Rect, _radius: u8, _strength: u8) {}

/// Flat filled panel with a crisp 1px border.
pub fn paint_glass(
    p: &Painter,
    rect: Rect,
    radius: u8,
    fill: Color32,
    border: Color32,
    _shadow: bool,
) {
    p.rect_filled(rect, radius, fill);
    p.rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
}

/// Solid application background.
pub fn paint_background(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, 0, BG_BASE);
}

/// Standard card using egui's Frame (auto-sized content).
pub fn glass_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(6)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    glass_card(ui, add)
}

/// Card with a deep maroon background used for hero blocks.
pub fn hero_card<R>(ui: &mut Ui, strong: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let fill = if strong { MAROON } else { MAROON_DEEP };
    let border = if strong {
        Color32::from_rgb(92, 26, 38)
    } else {
        Color32::from_rgb(62, 22, 30)
    };
    let inner = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(6)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        });
    let rect = inner.response.rect;
    let p = ui.painter().clone();
    let clip_p = p.with_clip_rect(rect);
    p.circle_filled(
        Pos2::new(rect.left() + rect.width() * 0.14, rect.bottom() + rect.height() * 0.16),
        rect.width() * 0.42,
        Color32::from_rgba_unmultiplied(236, 28, 62, if strong { 30 } else { 20 }),
    );
    clip_p.rect_stroke(rect, 6, Stroke::new(1.0, border), StrokeKind::Inside);
    inner.inner
}

/// Fixed-size panel with a child UI laid out inside the padded rect.
pub fn panel(
    ui: &mut Ui,
    size: egui::Vec2,
    fill: Color32,
    border: Color32,
    margin: f32,
    add: impl FnOnce(&mut Ui),
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    {
        let p = ui.painter().clone();
        paint_glass(
            &p,
            rect,
            6,
            fill,
            if border == BORDER_SOFT { BORDER_SOFT } else { border },
            false,
        );
    }
    let inner = rect.shrink(margin);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    add(&mut child);
}

/// Maroon panel for hero blocks (soft red glow from bottom-left).
pub fn panel_hero(
    ui: &mut Ui,
    size: egui::Vec2,
    strong: bool,
    margin: f32,
    add: impl FnOnce(&mut Ui),
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    {
        let p = ui.painter().clone();
        let fill = if strong { MAROON } else { MAROON_DEEP };
        let border = if strong {
            Color32::from_rgb(88, 26, 38)
        } else {
            Color32::from_rgb(58, 22, 30)
        };
        p.rect_filled(rect, 6, fill);
        let clip_p = p.with_clip_rect(rect);
        let glow = Color32::from_rgba_unmultiplied(236, 28, 62, if strong { 34 } else { 22 });
        clip_p.circle_filled(
            Pos2::new(
                rect.left() + rect.width() * 0.12,
                rect.bottom() + rect.height() * 0.25,
            ),
            rect.width() * 0.52,
            glow,
        );
        clip_p.rect_filled(
            Rect::from_min_max(
                rect.min,
                Pos2::new(rect.right(), rect.top() + rect.height() * 0.45),
            ),
            0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 4),
        );
        p.rect_stroke(rect, 6, Stroke::new(1.0, border), StrokeKind::Inside);
    }
    let inner = rect.shrink(margin);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    add(&mut child);
}

pub fn right_aligned(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(w, height),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            add(ui);
        },
    );
}

// ---------------------------------------------------------------------------
// Small building blocks
// ---------------------------------------------------------------------------
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    Frame::new()
        .fill(bg)
        .corner_radius(4)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).font(nav(11.0)).color(fg));
        })
        .response
}

pub fn section_title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(display(21.0)).color(TEXT));
}

pub fn section_header(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(display(22.0)).color(TEXT));
}

pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(nav(12.5)).color(MUTED));
}

pub fn bar(ui: &mut Ui, width: f32, height: f32, pct: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let p = ui.painter();
    let r = (height * 0.5).round().clamp(1.0, 255.0) as u8;
    let radius = CornerRadius::same(r);
    p.rect_filled(rect, radius, Color32::from_rgb(28, 28, 33));
    let pct = pct.clamp(0.0, 100.0);
    if pct > 0.0 {
        let w = (rect.width() * pct / 100.0).max(height);
        let fill = Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        p.rect_filled(fill, radius, color);
    }
}

pub fn line_chart(ui: &mut Ui, size: egui::Vec2, series: &[(&[f32], Color32)]) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 4, Color32::from_rgb(13, 13, 16));

    let grid = Color32::from_rgb(25, 25, 30);
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        p.line_segment(
            [
                Pos2::new(rect.left() + 8.0, y),
                Pos2::new(rect.right() - 8.0, y),
            ],
            Stroke::new(1.0, grid),
        );
    }

    let peak = series
        .iter()
        .flat_map(|(d, _)| d.iter().copied())
        .fold(0.0f32, f32::max);
    let scale = (peak * 1.25).clamp(20.0, 100.0);
    let clip = p.with_clip_rect(rect.shrink(1.0));

    for (data, color) in series {
        if data.len() < 2 {
            continue;
        }
        let left = rect.left() + 8.0;
        let right = rect.right() - 8.0;
        let top = rect.top() + 10.0;
        let bottom = rect.bottom() - 8.0;
        let n = data.len();
        let pts: Vec<Pos2> = data
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = left + (right - left) * i as f32 / (n - 1) as f32;
                let y = bottom - (bottom - top) * (v.clamp(0.0, 100.0) / scale);
                Pos2::new(x, y)
            })
            .collect();

        let fill_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22);
        let mut poly = pts.clone();
        poly.push(Pos2::new(right, bottom));
        poly.push(Pos2::new(left, bottom));
        clip.add(Shape::convex_polygon(poly, fill_color, Stroke::NONE));
        clip.add(Shape::line(pts.clone(), Stroke::new(1.8, *color)));

        if let Some(last) = pts.last() {
            clip.circle_filled(*last, 3.0, *color);
        }
    }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------
fn paint_button_surface(
    p: &Painter,
    rect: Rect,
    radius: u8,
    fill: Color32,
    border: Color32,
) {
    p.rect_filled(rect, radius, fill);
    p.rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
}

/// White primary button with dark condensed italic text (reference "HOST").
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    primary_button_sized(ui, label, egui::vec2(0.0, 34.0))
}

pub fn primary_button_sized(ui: &mut Ui, label: &str, size: egui::Vec2) -> Response {
    let min_w = label.chars().count() as f32 * 8.4 + 40.0;
    let w = if size.x > 0.0 { size.x } else { min_w };
    let h = if size.y > 0.0 { size.y } else { 34.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter().clone();
    let (fill, border, text_color) = if resp.hovered() || resp.is_pointer_button_down_on() {
        (
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(8, 8, 10),
        )
    } else {
        (
            Color32::from_rgb(240, 240, 243),
            Color32::from_rgb(240, 240, 243),
            Color32::from_rgb(10, 10, 12),
        )
    };
    paint_button_surface(&p, rect, 5, fill, border);
    p.text(rect.center(), Align2::CENTER_CENTER, label, display(14.5), text_color);
    resp
}

/// Dark outlined button with white condensed italic text (reference "SETTINGS").
pub fn ghost_button(ui: &mut Ui, label: &str) -> Response {
    ghost_button_sized(ui, label, egui::vec2(0.0, 34.0))
}

pub fn ghost_button_sized(ui: &mut Ui, label: &str, size: egui::Vec2) -> Response {
    let min_w = label.chars().count() as f32 * 8.2 + 38.0;
    let w = if size.x > 0.0 { size.x } else { min_w };
    let h = if size.y > 0.0 { size.y } else { 34.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter().clone();
    let (fill, border) = if resp.hovered() || resp.is_pointer_button_down_on() {
        (SURFACE_ELEVATED, Color32::from_rgb(110, 110, 122))
    } else {
        (Color32::from_rgb(17, 17, 20), Color32::from_rgb(78, 78, 88))
    };
    paint_button_surface(&p, rect, 5, fill, border);
    p.text(rect.center(), Align2::CENTER_CENTER, label, display(14.5), TEXT);
    resp
}

pub fn link_button(ui: &mut Ui, label: &str) -> Response {
    let w = label.chars().count() as f32 * 6.6 + 14.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if resp.hovered() { TEXT } else { MUTED };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        nav(12.5),
        color,
    );
    resp
}

pub fn toggle(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let w = label.chars().count() as f32 * 7.0 + 26.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter().clone();
    let (fill, border, fg) = if selected {
        (ACCENT, ACCENT, TEXT)
    } else if resp.hovered() {
        (SURFACE_HOVER, Color32::from_rgb(70, 70, 80), TEXT)
    } else {
        (Color32::from_rgb(17, 17, 20), BORDER, MUTED)
    };
    paint_button_surface(&p, rect, 4, fill, border);
    p.text(rect.center(), Align2::CENTER_CENTER, label, nav(13.0), fg);
    resp
}

// ---------------------------------------------------------------------------
// Title bar widgets
// ---------------------------------------------------------------------------
pub fn tab_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let font = nav(15.0);
    let w = label.chars().count() as f32 * 7.8 + 22.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter().clone();
    if selected {
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 10.0, rect.bottom() - 3.0),
            Pos2::new(rect.right() - 10.0, rect.bottom() - 1.0),
        );
        p.rect_filled(bar, 1, ACCENT);
    }
    let color = if selected {
        TEXT
    } else if resp.hovered() {
        Color32::from_rgb(205, 205, 212)
    } else {
        MUTED
    };
    p.text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    resp
}

pub enum WinBtn {
    Minimize,
    Maximize,
    Close,
}

/// Square bordered window button (min / max / close), clearly visible.
pub fn window_button(ui: &mut Ui, kind: WinBtn) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 26.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let active = resp.is_pointer_button_down_on();
    let is_close = matches!(kind, WinBtn::Close);
    let (bg, fg, border) = if active {
        if is_close {
            (ACCENT_DIM, Color32::WHITE, ACCENT_DIM)
        } else {
            (SURFACE_HOVER, TEXT, Color32::from_rgb(90, 90, 102))
        }
    } else if hovered {
        if is_close {
            (ACCENT, Color32::WHITE, ACCENT)
        } else {
            (SURFACE_ELEVATED, TEXT, Color32::from_rgb(70, 70, 80))
        }
    } else {
        (
            Color32::from_rgb(15, 15, 18),
            Color32::from_rgb(198, 198, 208),
            Color32::from_rgb(56, 56, 66),
        )
    };
    let p = ui.painter().clone();
    paint_button_surface(&p, rect, 4, bg, border);
    let c = rect.center();
    let stroke = Stroke::new(1.4, fg);
    match kind {
        WinBtn::Minimize => {
            p.line_segment(
                [Pos2::new(c.x - 4.5, c.y), Pos2::new(c.x + 4.5, c.y)],
                stroke,
            );
        }
        WinBtn::Maximize => {
            let r = Rect::from_center_size(c, egui::vec2(8.0, 8.0));
            p.rect_stroke(r, 1, stroke, StrokeKind::Inside);
        }
        WinBtn::Close => {
            p.line_segment(
                [Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)],
                stroke,
            );
        }
    }
    resp
}

/// Square dark utility icon button for the title bar (30x30).
pub fn icon_button(ui: &mut Ui, kind: Icon, tinted: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let p = ui.painter().clone();
    let (bg, border, fg) = if tinted {
        (
            if hovered { accent_bg_strong() } else { accent_bg() },
            Color32::from_rgb(110, 28, 44),
            ACCENT_SOFT,
        )
    } else if hovered {
        (SURFACE_ELEVATED, Color32::from_rgb(70, 70, 80), TEXT)
    } else {
        (
            Color32::from_rgb(15, 15, 18),
            Color32::from_rgb(45, 45, 52),
            Color32::from_rgb(190, 190, 198),
        )
    };
    paint_button_surface(&p, rect, 4, bg, border);
    draw_icon(&p, rect.center(), 7.0, kind, fg);
    resp
}

/// Small red square badge with a white glyph.
pub fn icon_badge(ui: &mut Ui, size: f32, glyph: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 5, ACCENT);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        display(size * 0.62),
        Color32::WHITE,
    );
    resp
}

#[derive(Clone, Copy)]
pub enum Icon {
    Sun,
    Sliders,
    Shield,
    Refresh,
    Heart,
    Play,
    Check,
    Activity,
    Clock,
    Server,
    Search,
    Bolt,
    Globe,
    Download,
}

pub fn draw_icon(p: &Painter, c: Pos2, r: f32, kind: Icon, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    match kind {
        Icon::Sun => {
            p.circle_stroke(c, r * 0.38, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (s, cs) = a.sin_cos();
                p.line_segment(
                    [
                        Pos2::new(c.x + cs * r * 0.62, c.y + s * r * 0.62),
                        Pos2::new(c.x + cs * r * 0.95, c.y + s * r * 0.95),
                    ],
                    Stroke::new(1.4, color),
                );
            }
        }
        Icon::Sliders => {
            for (i, off) in [-0.55f32, 0.0, 0.55].iter().enumerate() {
                let y = c.y + off * r;
                p.line_segment(
                    [Pos2::new(c.x - r * 0.85, y), Pos2::new(c.x + r * 0.85, y)],
                    Stroke::new(1.4, color),
                );
                let knob_x = c.x + match i {
                    0 => 0.35,
                    1 => -0.25,
                    _ => 0.1,
                } * r;
                p.circle_filled(Pos2::new(knob_x, y), r * 0.26, SURFACE_ELEVATED);
                p.circle_stroke(Pos2::new(knob_x, y), r * 0.26, stroke);
            }
        }
        Icon::Shield => {
            let pts = vec![
                Pos2::new(c.x, c.y - r * 0.95),
                Pos2::new(c.x + r * 0.8, c.y - r * 0.58),
                Pos2::new(c.x + r * 0.8, c.y + r * 0.12),
                Pos2::new(c.x, c.y + r * 0.95),
                Pos2::new(c.x - r * 0.8, c.y + r * 0.12),
                Pos2::new(c.x - r * 0.8, c.y - r * 0.58),
            ];
            p.add(Shape::closed_line(pts, stroke));
        }
        Icon::Refresh => {
            let mut pts = Vec::new();
            let start = -2.4f32;
            let sweep = 4.6f32;
            for i in 0..18 {
                let a = start + sweep * i as f32 / 17.0;
                pts.push(Pos2::new(c.x + a.cos() * r * 0.72, c.y + a.sin() * r * 0.72));
            }
            let tip = *pts.last().unwrap();
            p.add(Shape::line(pts, stroke));
            p.line_segment(
                [tip, Pos2::new(tip.x + r * 0.15, tip.y - r * 0.5)],
                stroke,
            );
            p.line_segment(
                [tip, Pos2::new(tip.x + r * 0.5, tip.y - r * 0.12)],
                stroke,
            );
        }
        Icon::Heart => {
            let r1 = r * 0.4;
            p.circle_filled(Pos2::new(c.x - r * 0.36, c.y - r * 0.18), r1, color);
            p.circle_filled(Pos2::new(c.x + r * 0.36, c.y - r * 0.18), r1, color);
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - r * 0.74, c.y - r * 0.04),
                    Pos2::new(c.x + r * 0.74, c.y - r * 0.04),
                    Pos2::new(c.x, c.y + r * 0.88),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - r * 0.42, c.y - r * 0.62),
                    Pos2::new(c.x + r * 0.68, c.y),
                    Pos2::new(c.x - r * 0.42, c.y + r * 0.62),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Check => {
            p.add(Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.62, c.y + r * 0.02),
                    Pos2::new(c.x - r * 0.16, c.y + r * 0.48),
                    Pos2::new(c.x + r * 0.68, c.y - r * 0.48),
                ],
                Stroke::new(1.8, color),
            ));
        }
        Icon::Activity => {
            p.add(Shape::line(
                vec![
                    Pos2::new(c.x - r, c.y),
                    Pos2::new(c.x - r * 0.5, c.y),
                    Pos2::new(c.x - r * 0.25, c.y - r * 0.62),
                    Pos2::new(c.x, c.y + r * 0.52),
                    Pos2::new(c.x + r * 0.28, c.y - r * 0.22),
                    Pos2::new(c.x + r * 0.5, c.y),
                    Pos2::new(c.x + r, c.y),
                ],
                Stroke::new(1.6, color),
            ));
        }
        Icon::Clock => {
            p.circle_stroke(c, r * 0.82, stroke);
            p.line_segment([c, Pos2::new(c.x, c.y - r * 0.5)], Stroke::new(1.4, color));
            p.line_segment(
                [c, Pos2::new(c.x + r * 0.36, c.y + r * 0.12)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Server => {
            for off in [-0.45f32, 0.45] {
                let rect = Rect::from_center_size(
                    Pos2::new(c.x, c.y + off * r),
                    egui::vec2(r * 1.7, r * 0.62),
                );
                p.rect_stroke(rect, 2, stroke, StrokeKind::Inside);
                p.circle_filled(Pos2::new(rect.left() + r * 0.3, rect.center().y), 1.2, color);
            }
        }
        Icon::Search => {
            p.circle_stroke(Pos2::new(c.x - r * 0.18, c.y - r * 0.18), r * 0.58, stroke);
            p.line_segment(
                [
                    Pos2::new(c.x + r * 0.24, c.y + r * 0.24),
                    Pos2::new(c.x + r * 0.8, c.y + r * 0.8),
                ],
                stroke,
            );
        }
        Icon::Bolt => {
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + r * 0.18, c.y - r * 0.95),
                    Pos2::new(c.x - r * 0.55, c.y + r * 0.12),
                    Pos2::new(c.x - r * 0.02, c.y + r * 0.12),
                    Pos2::new(c.x - r * 0.2, c.y + r * 0.95),
                    Pos2::new(c.x + r * 0.58, c.y - r * 0.16),
                    Pos2::new(c.x + r * 0.04, c.y - r * 0.16),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Globe => {
            p.circle_stroke(c, r * 0.85, stroke);
            p.line_segment(
                [Pos2::new(c.x - r * 0.85, c.y), Pos2::new(c.x + r * 0.85, c.y)],
                Stroke::new(1.2, color),
            );
            p.line_segment(
                [Pos2::new(c.x, c.y - r * 0.85), Pos2::new(c.x, c.y + r * 0.85)],
                Stroke::new(1.2, color),
            );
        }
        Icon::Download => {
            // downward arrow
            p.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.9),
                    Pos2::new(c.x, c.y + r * 0.28),
                ],
                stroke,
            );
            p.add(Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.45, c.y - r * 0.16),
                    Pos2::new(c.x, c.y + r * 0.3),
                    Pos2::new(c.x + r * 0.45, c.y - r * 0.16),
                ],
                stroke,
            ));
            // tray
            p.add(Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.85, c.y + r * 0.42),
                    Pos2::new(c.x - r * 0.85, c.y + r * 0.85),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.85),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.42),
                ],
                stroke,
            ));
        }
    }
}

pub fn orbit_icon(
    ui: &mut Ui,
    size: f32,
    fill: Color32,
    border: Color32,
    kind: Icon,
    color: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let p = ui.painter();
    if fill != Color32::TRANSPARENT {
        p.rect_filled(rect, 4, fill);
    }
    if border != Color32::TRANSPARENT {
        p.rect_stroke(rect, 4, Stroke::new(1.0, border), StrokeKind::Inside);
    }
    draw_icon(p, rect.center(), size * 0.28, kind, color);
}

// ---------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars == 0 {
        String::new()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn fit(s: &str, width: f32, font_size: f32) -> String {
    let avg = (font_size * 0.56).max(4.0);
    let max_chars = (width / avg).floor() as usize;
    truncate_chars(s, max_chars.max(1))
}

pub fn row_frame(
    ui: &mut Ui,
    height: f32,
    selected: bool,
    alert: bool,
) -> (Rect, Response, Painter) {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, height), Sense::click());
    let p = ui.painter().clone();
    let bg = if alert {
        Color32::from_rgba_unmultiplied(236, 28, 62, 26)
    } else if selected {
        Color32::from_rgba_unmultiplied(236, 28, 62, 22)
    } else if resp.hovered() {
        SURFACE_ELEVATED
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        p.rect_filled(rect, 4, bg);
    }
    if alert || selected {
        let strip = Rect::from_min_max(rect.min, Pos2::new(rect.left() + 2.5, rect.bottom()));
        p.rect_filled(strip, 1, ACCENT);
    }
    (rect, resp, p)
}

pub fn paint_cell(
    p: &Painter,
    x: f32,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    right_aligned: bool,
) {
    if right_aligned {
        p.text(
            Pos2::new(x, rect.center().y),
            Align2::RIGHT_CENTER,
            text,
            font,
            color,
        );
    } else {
        p.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font,
            color,
        );
    }
}

pub fn table_header(ui: &mut Ui, height: f32, paint: impl FnOnce(&Painter, Rect)) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), Sense::hover());
    let p = ui.painter().clone();
    paint(&p, rect);
    let line = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - 1.0),
        Pos2::new(rect.right(), rect.bottom()),
    );
    p.rect_filled(line, 0, BORDER);
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{b:.0} B")
    }
}
