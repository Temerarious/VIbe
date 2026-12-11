//! The launcher's outline icons, painted with egui's painter: no picture
//! files. Each icon is drawn in a square of side `min(w, h)` centred in the
//! rect it is given, with a stroke of about a twelfth of that side and round
//! ends, so every icon has the same weight beside the others.
#![allow(dead_code)] // a small library of its own: not every piece is used yet

use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    /// The Library: a small game cartridge.
    Cartridge,
    /// The Build Manager: a hammer and a screwdriver, crossed.
    Tools,
    /// The Download Manager: an arrow down into a line.
    Download,
    /// Mods: a soldering iron on a circuit board.
    Solder,
    /// Settings.
    Gear,
    Plus,
    Play,
    Stop,
    Back,
    Keyboard,
    Controller,
    Export,
    Folder,
    Trash,
    Check,
    Search,
    Refresh,
    Info,
    Star,
    Warning,
    Build,
    Cpu,
    /// News: a folded newspaper, outlined.
    News,
    /// Go fullscreen: four corners pointing out.
    Fullscreen,
    /// Leave fullscreen: four corners pointing in.
    Windowed,
}

impl Icon {
    pub const ALL: [Icon; 25] = [
        Icon::Cartridge,
        Icon::Tools,
        Icon::Download,
        Icon::Solder,
        Icon::Gear,
        Icon::Plus,
        Icon::Play,
        Icon::Stop,
        Icon::Back,
        Icon::Keyboard,
        Icon::Controller,
        Icon::Export,
        Icon::Folder,
        Icon::Trash,
        Icon::Check,
        Icon::Search,
        Icon::Refresh,
        Icon::Info,
        Icon::Star,
        Icon::Warning,
        Icon::Build,
        Icon::Cpu,
        Icon::News,
        Icon::Fullscreen,
        Icon::Windowed,
    ];
}

/// Draws in a unit box: coordinates from -1 to 1 on both axes, y down.
struct Pen<'a> {
    p: &'a egui::Painter,
    c: Pos2,
    s: f32,
    stroke: Stroke,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.c + vec2(x, y) * self.s
    }
    fn dot(&self, at: Pos2) {
        self.p.circle_filled(at, self.stroke.width / 2.0, self.stroke.color);
    }
    /// An open line through the points, with round ends and joins.
    fn line(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(egui::Shape::line(pts.clone(), self.stroke));
        for q in pts {
            self.dot(q);
        }
    }
    /// A closed outline through the points, with round joins.
    fn closed(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.p.add(egui::Shape::closed_line(pts.clone(), self.stroke));
        for q in pts {
            self.dot(q);
        }
    }
    fn closed_smooth(&self, pts: &[Pos2]) {
        self.p.add(egui::Shape::closed_line(pts.to_vec(), self.stroke));
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.at(x, y), r * self.s, self.stroke);
    }
    fn disc(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.at(x, y), r * self.s, self.stroke.color);
    }
    /// A rectangle with rounded corners, outlined.
    fn rrect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) {
        let rect = Rect::from_min_max(self.at(x0, y0), self.at(x1, y1));
        self.p.rect_stroke(rect, r * self.s, self.stroke, egui::StrokeKind::Middle);
    }
    /// A rectangle of half-length `hl` along `dir` and half-width `hw`
    /// across it, centred at (`cx`, `cy`), as a closed outline.
    fn bar(&self, cx: f32, cy: f32, dir: Vec2, hl: f32, hw: f32) {
        let d = dir.normalized();
        let n = vec2(-d.y, d.x);
        let c = vec2(cx, cy);
        let pts = [c + d * hl + n * hw, c + d * hl - n * hw, c - d * hl - n * hw, c - d * hl + n * hw];
        let pts: Vec<(f32, f32)> = pts.iter().map(|v| (v.x, v.y)).collect();
        self.closed(&pts);
    }
    /// A capsule (a bar with round ends) along `dir`.
    fn capsule(&self, cx: f32, cy: f32, dir: Vec2, hl: f32, hw: f32) {
        let d = dir.normalized();
        let n = vec2(-d.y, d.x);
        let c = vec2(cx, cy);
        let mut pts = Vec::new();
        let steps = 10;
        for (end, sign) in [(c + d * (hl - hw), 1.0f32), (c - d * (hl - hw), -1.0)] {
            for k in 0..=steps {
                let a = std::f32::consts::PI * k as f32 / steps as f32;
                let v = end + (d * a.sin() * sign + n * a.cos() * sign) * hw;
                pts.push(self.at(v.x, v.y));
            }
        }
        self.closed_smooth(&pts);
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
        let steps = 28;
        (0..=steps).map(|k| {
            let a = from + (to - from) * k as f32 / steps as f32;
            (cx + r * a.cos(), cy + r * a.sin())
        }).collect()
    }
}

/// Paints `icon` as an outline in `color`, centred in `rect`.
pub fn paint(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    if side <= 1.0 {
        return;
    }
    let pen = Pen { p, c: rect.center(), s: side * 0.42, stroke: Stroke::new((side / 12.0).max(1.0), color) };
    use std::f32::consts::{PI, TAU};
    match icon {
        Icon::Cartridge => {
            // A small-form cartridge: a notched body, a label, and contacts.
            pen.closed(&[(-0.62, -0.9), (0.34, -0.9), (0.62, -0.62), (0.62, 0.9), (-0.62, 0.9)]);
            pen.rrect(-0.36, -0.52, 0.36, 0.16, 0.08);
            for x in [-0.3, -0.1, 0.1, 0.3] {
                pen.line(&[(x, 0.5), (x, 0.66)]);
            }
        }
        Icon::Tools => {
            // Hammer: handle to the bottom-left, head across it at the top-right.
            let e = vec2(-1.0, 1.0).normalized();
            let hc = e * 0.22;
            pen.capsule(hc.x, hc.y, e, 0.66, 0.085);
            let head = e * -0.56;
            let across = vec2(-e.y, e.x);
            pen.bar(head.x, head.y, across, 0.46, 0.17);
            // Screwdriver: grip to the bottom-right, blade to the top-left.
            let u = vec2(1.0, 1.0).normalized();
            let g = u * 0.52;
            pen.capsule(g.x, g.y, u, 0.34, 0.16);
            let a = u * 0.18;
            let b = u * -0.62;
            pen.line(&[(a.x, a.y), (b.x, b.y)]);
            let t = u * -0.8;
            let n = vec2(-u.y, u.x) * 0.08;
            pen.line(&[(b.x + n.x, b.y + n.y), (t.x, t.y), (b.x - n.x, b.y - n.y)]);
        }
        Icon::Download => {
            pen.line(&[(0.0, -0.85), (0.0, 0.32)]);
            pen.line(&[(-0.42, -0.08), (0.0, 0.34), (0.42, -0.08)]);
            pen.line(&[(-0.72, 0.8), (0.72, 0.8)]);
        }
        Icon::Solder => {
            // The board, one trace between two pads, and a joint being made.
            pen.rrect(-0.9, 0.24, 0.9, 0.86, 0.1);
            pen.circle(-0.6, 0.56, 0.09);
            pen.circle(0.6, 0.56, 0.09);
            pen.line(&[(-0.5, 0.56), (-0.14, 0.56)]);
            pen.line(&[(0.14, 0.56), (0.5, 0.56)]);
            pen.disc(0.0, 0.56, 0.1);
            // The iron, its tip on the joint.
            let u = vec2(0.72, -0.7).normalized();
            let tip = vec2(-0.02, 0.42);
            let b = tip + u * 0.62;
            pen.line(&[(tip.x, tip.y), (b.x, b.y)]);
            let h = tip + u * 1.0;
            pen.capsule(h.x, h.y, u, 0.34, 0.14);
            // A wisp of smoke.
            pen.line(&[(-0.34, 0.12), (-0.44, -0.08), (-0.32, -0.28), (-0.42, -0.5)]);
        }
        Icon::Gear => {
            let teeth = 8;
            let (outer, inner) = (0.9, 0.66);
            let mut pts = Vec::new();
            for k in 0..teeth {
                let a = TAU * k as f32 / teeth as f32;
                let w = TAU / teeth as f32;
                for (da, r) in [(-0.3, inner), (-0.17, outer), (0.17, outer), (0.3, inner)] {
                    let ang = a + da * w * 1.0;
                    pts.push(pen.at(r * ang.cos(), r * ang.sin()));
                }
            }
            pen.closed_smooth(&pts);
            pen.circle(0.0, 0.0, 0.28);
        }
        Icon::Plus => {
            pen.line(&[(0.0, -0.75), (0.0, 0.75)]);
            pen.line(&[(-0.75, 0.0), (0.75, 0.0)]);
        }
        Icon::Play => {
            pen.closed(&[(-0.45, -0.75), (0.75, 0.0), (-0.45, 0.75)]);
        }
        Icon::Stop => {
            pen.rrect(-0.66, -0.66, 0.66, 0.66, 0.14);
        }
        Icon::Back => {
            pen.line(&[(0.75, 0.0), (-0.65, 0.0)]);
            pen.line(&[(-0.18, -0.48), (-0.68, 0.0), (-0.18, 0.48)]);
        }
        Icon::Keyboard => {
            pen.rrect(-0.95, -0.55, 0.95, 0.55, 0.14);
            for (row, y) in [(0, -0.26), (1, 0.0)] {
                let n = if row == 0 { 6 } else { 5 };
                for k in 0..n {
                    let x = -0.62 + 1.24 * k as f32 / (n - 1) as f32;
                    let x = if row == 1 { x * 0.86 } else { x };
                    pen.disc(x, y, 0.065);
                }
            }
            pen.line(&[(-0.4, 0.28), (0.4, 0.28)]);
        }
        Icon::Controller => {
            // A generic pad: one smooth outline with two grips.
            let mut pts = Vec::new();
            let half: Vec<(f32, f32)> = vec![
                (0.0, -0.42),
                (0.42, -0.42),
                (0.62, -0.4),
                (0.78, -0.3),
                (0.9, -0.06),
                (0.96, 0.24),
                (0.94, 0.48),
                (0.84, 0.62),
                (0.68, 0.62),
                (0.54, 0.46),
                (0.4, 0.26),
                (0.2, 0.2),
                (0.0, 0.2),
            ];
            let mut ring: Vec<Pos2> = half.iter().map(|&(x, y)| pen.at(x, y)).collect();
            ring.extend(half.iter().rev().skip(1).take(half.len() - 2).map(|&(x, y)| pen.at(-x, y)));
            pts.extend(smooth(&ring, 6));
            pen.closed_smooth(&pts);
            // D-pad cross and four buttons, mirrored.
            pen.line(&[(-0.52, -0.16), (-0.52, 0.12)]);
            pen.line(&[(-0.66, -0.02), (-0.38, -0.02)]);
            for (x, y) in [(0.52, -0.18), (0.52, 0.14), (0.36, -0.02), (0.68, -0.02)] {
                pen.disc(x, y, 0.06);
            }
        }
        Icon::Export => {
            pen.line(&[(-0.38, -0.08), (-0.72, -0.08), (-0.72, 0.82), (0.72, 0.82), (0.72, -0.08), (0.38, -0.08)]);
            pen.line(&[(0.0, 0.42), (0.0, -0.86)]);
            pen.line(&[(-0.36, -0.5), (0.0, -0.86), (0.36, -0.5)]);
        }
        Icon::Folder => {
            pen.closed(&[(-0.88, -0.62), (-0.3, -0.62), (-0.14, -0.44), (0.88, -0.44), (0.88, 0.7), (-0.88, 0.7)]);
            pen.line(&[(-0.88, -0.18), (0.88, -0.18)]);
        }
        Icon::Trash => {
            pen.line(&[(-0.78, -0.58), (0.78, -0.58)]);
            pen.line(&[(-0.26, -0.58), (-0.2, -0.84), (0.2, -0.84), (0.26, -0.58)]);
            pen.line(&[(-0.58, -0.58), (-0.48, 0.86), (0.48, 0.86), (0.58, -0.58)]);
            for x in [-0.2, 0.2] {
                pen.line(&[(x, -0.28), (x, 0.56)]);
            }
        }
        Icon::Check => {
            pen.line(&[(-0.7, 0.02), (-0.22, 0.5), (0.72, -0.48)]);
        }
        Icon::Search => {
            pen.circle(-0.14, -0.14, 0.52);
            pen.line(&[(0.25, 0.25), (0.76, 0.76)]);
        }
        Icon::Refresh => {
            // A circle, open at the top, its arrowhead pointing on round it.
            let (from, to) = (-PI / 2.0 + 0.5, -PI / 2.0 + TAU - 0.35);
            let pts = pen.arc(0.0, 0.0, 0.68, from, to);
            pen.line(&pts);
            let (ex, ey) = pts[pts.len() - 1];
            let along = vec2(-to.sin(), to.cos());
            let out = vec2(to.cos(), to.sin());
            let tip = vec2(ex, ey) + along * 0.12;
            let w1 = tip - along * 0.34 + out * 0.26;
            let w2 = tip - along * 0.34 - out * 0.26;
            pen.line(&[(w1.x, w1.y), (tip.x, tip.y), (w2.x, w2.y)]);
        }
        Icon::News => {
            // A newspaper: the front page with a folded edge at the right,
            // the masthead, a picture box and the lines of a column.
            pen.closed(&[(-0.9, -0.72), (0.6, -0.72), (0.6, 0.62), (0.72, 0.76), (-0.78, 0.76), (-0.9, 0.62)]);
            pen.line(&[(0.6, -0.36), (0.9, -0.36), (0.9, 0.6), (0.72, 0.76)]);
            pen.line(&[(-0.64, -0.46), (0.34, -0.46)]);
            pen.rrect(-0.64, -0.2, -0.16, 0.24, 0.04);
            for y in [-0.18, 0.02, 0.22] {
                pen.line(&[(0.04, y), (0.34, y)]);
            }
            pen.line(&[(-0.64, 0.48), (0.34, 0.48)]);
        }
        Icon::Fullscreen => {
            for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pen.line(&[(x * 0.82, y * 0.34), (x * 0.82, y * 0.82), (x * 0.34, y * 0.82)]);
            }
        }
        Icon::Windowed => {
            for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pen.line(&[(x * 0.82, y * 0.3), (x * 0.3, y * 0.3), (x * 0.3, y * 0.82)]);
            }
        }
        Icon::Info => {
            pen.circle(0.0, 0.0, 0.86);
            pen.disc(0.0, -0.42, 0.09);
            pen.line(&[(0.0, -0.1), (0.0, 0.48)]);
        }
        Icon::Star => {
            let mut pts = Vec::new();
            for k in 0..10 {
                let r = if k % 2 == 0 { 0.9 } else { 0.4 };
                let a = -PI / 2.0 + PI * k as f32 / 5.0;
                pts.push((r * a.cos(), r * a.sin() + 0.06));
            }
            pen.closed(&pts);
        }
        Icon::Warning => {
            pen.closed(&[(0.0, -0.84), (0.9, 0.74), (-0.9, 0.74)]);
            pen.line(&[(0.0, -0.3), (0.0, 0.2)]);
            pen.disc(0.0, 0.46, 0.08);
        }
        Icon::Build => {
            // A block, drawn as a cube.
            let r = 0.84;
            let hex: Vec<(f32, f32)> =
                (0..6).map(|k| {
                    let a = -PI / 2.0 + TAU * k as f32 / 6.0;
                    (r * a.cos(), r * a.sin())
                }).collect();
            pen.closed(&hex);
            pen.line(&[hex[5], (0.0, 0.0), hex[1]]);
            pen.line(&[(0.0, 0.0), hex[3]]);
        }
        Icon::Cpu => {
            pen.rrect(-0.56, -0.56, 0.56, 0.56, 0.1);
            pen.rrect(-0.26, -0.26, 0.26, 0.26, 0.04);
            for k in [-0.3, 0.0, 0.3] {
                pen.line(&[(k, -0.56), (k, -0.84)]);
                pen.line(&[(k, 0.56), (k, 0.84)]);
                pen.line(&[(-0.56, k), (-0.84, k)]);
                pen.line(&[(0.56, k), (0.84, k)]);
            }
        }
    }
}

/// A closed Catmull-Rom curve through `pts`, `n` points per span.
fn smooth(pts: &[Pos2], n: usize) -> Vec<Pos2> {
    let len = pts.len();
    let mut out = Vec::with_capacity(len * n);
    for i in 0..len {
        let (p0, p1, p2, p3) = (pts[(i + len - 1) % len], pts[i], pts[(i + 1) % len], pts[(i + 2) % len]);
        for k in 0..n {
            let t = k as f32 / n as f32;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push(pos2(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y)));
        }
    }
    out
}

/// Lighter, by `t` (0 to 1) towards white.
fn lift(c: Color32, t: f32) -> Color32 {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

/// The ring a focused control wears: a soft white glow around `rect`.
pub fn focus_ring(p: &egui::Painter, rect: Rect, radius: f32) {
    p.rect_stroke(rect.expand(3.0), radius + 3.0, Stroke::new(2.0_f32, Color32::from_white_alpha(230)), egui::StrokeKind::Middle);
    p.rect_stroke(rect.expand(6.0), radius + 6.0, Stroke::new(3.0_f32, Color32::from_white_alpha(40)), egui::StrokeKind::Middle);
}

/// A rounded button of `size`: `icon` and `label` side by side as one group
/// in its middle. Brighter under the pointer; a white ring when it has the
/// keyboard's or the controller's focus. An empty label shows the icon alone.
pub fn button(ui: &mut egui::Ui, icon: Icon, label: &str, size: Vec2, fill: Color32, text: Color32) -> Response {
    let enabled = ui.is_enabled();
    let response = ui.allocate_response(size, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let rect = response.rect;
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let radius = (size.y * 0.28).clamp(6.0, 14.0);
        let mut bg = fill;
        if !enabled {
            bg = bg.gamma_multiply(0.45);
        } else if response.is_pointer_button_down_on() {
            bg = lift(bg, 0.04);
        } else if response.hovered() || response.has_focus() {
            bg = lift(bg, 0.14);
        }
        p.rect_filled(rect, radius, bg);
        let ink = if enabled { text } else { text.gamma_multiply(0.5) };
        let font = egui::FontId::proportional((size.y * 0.36).clamp(12.0, 20.0));
        let galley = p.layout_no_wrap(label.to_owned(), font, ink);
        let icon_side = (galley.size().y * 1.3).max(size.y * 0.42).min(size.y * 0.62);
        let gap = if label.is_empty() { 0.0 } else { icon_side * 0.45 };
        let total = icon_side + gap + galley.size().x;
        let x0 = rect.center().x - total / 2.0;
        let icon_rect = Rect::from_center_size(pos2(x0 + icon_side / 2.0, rect.center().y), Vec2::splat(icon_side));
        paint(p, icon_rect, icon, ink);
        if !label.is_empty() {
            let at = pos2(x0 + icon_side + gap, rect.center().y - galley.size().y / 2.0);
            p.galley(at, galley, ink);
        }
        if response.has_focus() {
            focus_ring(p, rect, radius);
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A round button of diameter `size` with `icon` alone, and its tooltip.
pub fn icon_only(ui: &mut egui::Ui, icon: Icon, size: f32, tooltip: &str) -> Response {
    let enabled = ui.is_enabled();
    let response = ui.allocate_response(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    let rect = response.rect;
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let v = &ui.visuals().widgets;
        let (bg, ink) = if !enabled {
            (v.inactive.weak_bg_fill.gamma_multiply(0.5), v.inactive.fg_stroke.color.gamma_multiply(0.5))
        } else if response.hovered() || response.has_focus() {
            (v.hovered.weak_bg_fill, v.hovered.fg_stroke.color)
        } else {
            (v.inactive.weak_bg_fill, v.inactive.fg_stroke.color)
        };
        p.circle_filled(rect.center(), size / 2.0, bg);
        paint(p, rect.shrink(size * 0.26), icon, ink);
        if response.has_focus() {
            p.circle_stroke(rect.center(), size / 2.0 + 3.0, Stroke::new(2.0_f32, Color32::from_white_alpha(230)));
        }
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tooltip.is_empty() { response } else { response.on_hover_text(tooltip) }
}
