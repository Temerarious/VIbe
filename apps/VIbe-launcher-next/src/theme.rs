//! The launcher's themes: a palette each, the egui style built from it, and
//! a procedural background painted behind the whole window (no picture
//! files). Backgrounds stay dark so text on them reads, scale to any size
//! (the Settings page shows them as small thumbnails), and may drift slowly
//! with `time` while looking finished when still.
#![allow(dead_code)] // a small library of its own: not every piece is used yet

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

pub struct Theme {
    pub name: &'static str,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub panel_hi: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub good: Color32,
    pub bad: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const GOOD: Color32 = rgb(52, 196, 92);
const BAD: Color32 = rgb(222, 72, 72);

pub const THEMES: [Theme; 10] = [
    Theme {
        name: "Night Coast",
        accent: rgb(200, 40, 52),
        accent_soft: rgb(96, 34, 70),
        bg: rgb(14, 8, 22),
        panel: rgb(26, 18, 36),
        panel_hi: rgb(40, 28, 54),
        text: rgb(238, 232, 246),
        weak: rgb(158, 146, 178),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Aurora",
        accent: rgb(48, 200, 150),
        accent_soft: rgb(28, 78, 80),
        bg: rgb(6, 12, 24),
        panel: rgb(14, 24, 38),
        panel_hi: rgb(24, 38, 56),
        text: rgb(226, 242, 240),
        weak: rgb(140, 170, 176),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Ember",
        accent: rgb(236, 112, 36),
        accent_soft: rgb(96, 44, 20),
        bg: rgb(16, 9, 6),
        panel: rgb(32, 20, 14),
        panel_hi: rgb(50, 32, 22),
        text: rgb(248, 234, 222),
        weak: rgb(180, 150, 128),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Deep Ocean",
        accent: rgb(40, 150, 230),
        accent_soft: rgb(20, 60, 96),
        bg: rgb(4, 14, 26),
        panel: rgb(10, 28, 44),
        panel_hi: rgb(18, 42, 64),
        text: rgb(224, 238, 250),
        weak: rgb(134, 164, 190),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Neon Grid",
        accent: rgb(255, 60, 172),
        accent_soft: rgb(90, 30, 96),
        bg: rgb(12, 6, 28),
        panel: rgb(24, 14, 46),
        panel_hi: rgb(38, 24, 68),
        text: rgb(246, 232, 255),
        weak: rgb(168, 146, 200),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Forest Mist",
        accent: rgb(108, 190, 92),
        accent_soft: rgb(40, 72, 44),
        bg: rgb(8, 16, 12),
        panel: rgb(18, 30, 22),
        panel_hi: rgb(28, 44, 32),
        text: rgb(230, 242, 228),
        weak: rgb(146, 170, 146),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Carbon",
        accent: rgb(232, 232, 236),
        accent_soft: rgb(60, 62, 70),
        bg: rgb(12, 12, 14),
        panel: rgb(24, 24, 28),
        panel_hi: rgb(38, 38, 44),
        text: rgb(236, 236, 240),
        weak: rgb(150, 150, 160),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Sakura Dusk",
        accent: rgb(244, 130, 170),
        accent_soft: rgb(96, 48, 80),
        bg: rgb(22, 12, 26),
        panel: rgb(38, 22, 42),
        panel_hi: rgb(56, 34, 60),
        text: rgb(252, 236, 244),
        weak: rgb(190, 156, 180),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Glacier",
        accent: rgb(120, 206, 240),
        accent_soft: rgb(44, 76, 98),
        bg: rgb(10, 18, 28),
        panel: rgb(20, 32, 46),
        panel_hi: rgb(32, 48, 66),
        text: rgb(234, 244, 252),
        weak: rgb(150, 172, 192),
        good: GOOD,
        bad: BAD,
    },
    Theme {
        name: "Solar Flare",
        accent: rgb(255, 196, 48),
        accent_soft: rgb(100, 60, 16),
        bg: rgb(18, 6, 4),
        panel: rgb(36, 16, 10),
        panel_hi: rgb(56, 26, 16),
        text: rgb(255, 240, 220),
        weak: rgb(196, 158, 120),
        good: GOOD,
        bad: BAD,
    },
];

/// Sets egui's style from `t`: dark, rounded, roomy, with the accent on
/// hover and selection and a plain white ring on the focused control.
pub fn apply(ctx: &egui::Context, t: &Theme) {
    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = None;
    v.panel_fill = t.bg;
    v.window_fill = t.panel;
    v.window_stroke = Stroke::new(1.0_f32, t.panel_hi);
    v.window_corner_radius = 12.0.into();
    v.menu_corner_radius = 10.0.into();
    v.faint_bg_color = t.panel;
    v.extreme_bg_color = darken(t.bg, 0.4);
    v.code_bg_color = t.panel_hi;
    v.hyperlink_color = t.accent;
    v.warn_fg_color = rgb(255, 196, 96);
    v.error_fg_color = t.bad;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(2.0_f32, Color32::WHITE);
    let w = &mut v.widgets;
    let radius: egui::CornerRadius = 10.0.into();
    w.noninteractive.bg_fill = t.panel;
    w.noninteractive.weak_bg_fill = t.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.panel_hi);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.noninteractive.corner_radius = radius;
    w.inactive.bg_fill = t.panel_hi;
    w.inactive.weak_bg_fill = t.panel_hi;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.inactive.corner_radius = radius;
    w.hovered.bg_fill = t.accent_soft;
    w.hovered.weak_bg_fill = t.accent_soft;
    w.hovered.bg_stroke = Stroke::new(1.5_f32, t.accent);
    w.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 1.0;
    // `active` is also how egui draws the focused control: a clear ring.
    w.active.bg_fill = t.accent;
    w.active.weak_bg_fill = t.accent_soft;
    w.active.bg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
    w.active.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
    w.active.corner_radius = radius;
    w.active.expansion = 1.0;
    w.open.bg_fill = t.panel_hi;
    w.open.weak_bg_fill = t.panel_hi;
    w.open.bg_stroke = Stroke::new(1.0_f32, t.accent);
    w.open.fg_stroke = Stroke::new(1.0_f32, t.text);
    w.open.corner_radius = radius;
    ctx.style_mut(|s| {
        s.visuals = v;
        s.spacing.button_padding = vec2(12.0, 8.0);
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.interact_size.y = 30.0;
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles = [
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(26.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
    });
}

// ---- Painting helpers ----

fn darken(c: Color32, t: f32) -> Color32 {
    let f = |v: u8| (v as f32 * (1.0 - t)).round() as u8;
    rgb(f(c.r()), f(c.g()), f(c.b()))
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

/// A color with `a` alpha (0 to 1), premultiplied as egui wants it.
fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// A stable pseudo-random number in 0..1 for `i`.
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

/// A vertical gradient through `stops` (position 0..1, color).
fn gradient(p: &egui::Painter, rect: Rect, stops: &[(f32, Color32)]) {
    let mut mesh = egui::Mesh::default();
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        let y0 = rect.top() + rect.height() * t0;
        let y1 = rect.top() + rect.height() * t1;
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(rect.left(), y0), c0);
        mesh.colored_vertex(pos2(rect.right(), y0), c0);
        mesh.colored_vertex(pos2(rect.right(), y1), c1);
        mesh.colored_vertex(pos2(rect.left(), y1), c1);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A soft round glow: `color` in the middle, fading to nothing at its rim.
fn glow(p: &egui::Painter, c: Pos2, r: Vec2, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, color);
    let n = 40;
    for k in 0..n {
        let a = std::f32::consts::TAU * k as f32 / n as f32;
        mesh.colored_vertex(c + vec2(a.cos() * r.x, a.sin() * r.y), Color32::TRANSPARENT);
    }
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A wavy band across the rect: bright along `y(x)`, fading above and below.
fn ribbon(p: &egui::Painter, rect: Rect, color: Color32, thick: f32, y: impl Fn(f32) -> f32) {
    let mut mesh = egui::Mesh::default();
    let n = 64;
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let x = rect.left() + rect.width() * t;
        let yy = y(t);
        let fade = (t * std::f32::consts::PI).sin().powf(0.6);
        mesh.colored_vertex(pos2(x, yy - thick * 1.6), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(x, yy), alpha(color, fade * color.a() as f32 / 255.0));
        mesh.colored_vertex(pos2(x, yy + thick * 0.5), Color32::TRANSPARENT);
    }
    for k in 0..n {
        let b = (k * 3) as u32;
        for (a0, a1) in [(0, 1), (1, 2)] {
            mesh.add_triangle(b + a0, b + a1, b + 3 + a1);
            mesh.add_triangle(b + a0, b + 3 + a1, b + 3 + a0);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

fn stars(p: &egui::Painter, rect: Rect, count: u32, top_share: f32, seed: u32, time: f64, unit: f32) {
    for i in 0..count {
        let x = rect.left() + hash(seed + i * 3) * rect.width();
        let y = rect.top() + hash(seed + i * 3 + 1) * rect.height() * top_share;
        let tw = 0.55 + 0.45 * ((time as f32 * 0.8 + hash(seed + i * 3 + 2) * 40.0).sin() * 0.5 + 0.5);
        let r = (0.5 + hash(seed + i * 7) * 1.1) * unit;
        p.circle_filled(pos2(x, y), r, Color32::from_white_alpha((150.0 * tw) as u8));
    }
}

/// A filled silhouette: the polygon under a line of points down to the
/// rect's bottom (triangulated as columns, so it may be concave).
fn silhouette(p: &egui::Painter, rect: Rect, color: Color32, pts: &[Pos2]) {
    let mut mesh = egui::Mesh::default();
    for w in pts.windows(2) {
        let b = mesh.vertices.len() as u32;
        mesh.colored_vertex(w[0], color);
        mesh.colored_vertex(w[1], color);
        mesh.colored_vertex(pos2(w[1].x, rect.bottom()), color);
        mesh.colored_vertex(pos2(w[0].x, rect.bottom()), color);
        mesh.add_triangle(b, b + 1, b + 2);
        mesh.add_triangle(b, b + 2, b + 3);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// The window's background for theme `index` (wrapped into range), filling
/// `rect`.
pub fn paint_background(p: &egui::Painter, rect: Rect, index: usize, time: f64) {
    let p = &p.with_clip_rect(rect.intersect(p.clip_rect()));
    let (w, h) = (rect.width(), rect.height());
    // Sizes of dots and lines grow with the rect, so thumbnails look alike.
    let unit = (w.min(h * 1.6) / 900.0).clamp(0.35, 2.0);
    let t = time as f32;
    let at = |x: f32, y: f32| pos2(rect.left() + x * w, rect.top() + y * h);
    let th = &THEMES[index % THEMES.len()];
    match index % THEMES.len() {
        // Night Coast: violet sky over a dark city on the water.
        0 => {
            gradient(p, rect, &[(0.0, rgb(10, 4, 22)), (0.55, rgb(46, 14, 62)), (0.78, rgb(70, 16, 50)), (1.0, rgb(12, 4, 12))]);
            stars(p, rect, 90, 0.5, 11, time, unit);
            glow(p, at(0.5, 0.78), vec2(w * 0.55, h * 0.3), alpha(rgb(190, 90, 255), 0.35));
            glow(p, at(0.5, 0.8), vec2(w * 0.25, h * 0.12), alpha(th.accent, 0.35));
            // The skyline: slender towers, taller towards the middle, with lit windows.
            let mut pts = vec![at(0.0, 0.8)];
            let mut lit: Vec<(f32, f32, f32)> = Vec::new();
            let mut x: f32 = 0.0;
            let mut i = 0;
            while x < 1.0 {
                let bw = (10.0 + hash(300 + i) * 26.0) * unit.max(0.5) / w.max(1.0);
                let middle = 1.0 - ((x - 0.5).abs() * 1.3).min(0.85);
                let top = 0.8 - (0.025 + hash(400 + i).powf(1.8) * 0.22) * middle;
                pts.push(at(x, top));
                pts.push(at((x + bw).min(1.0), top));
                lit.push((x, bw, top));
                x += bw;
                i += 1;
            }
            pts.push(at(1.0, 0.8));
            silhouette(p, rect, rgb(8, 4, 14), &pts);
            for (k, &(x0, bw, top)) in lit.iter().enumerate() {
                let rows = ((0.8 - top) * h / (6.0 * unit.max(0.5))) as u32;
                for r in 0..rows.min(14) {
                    let seed = 2000 + k as u32 * 31 + r;
                    if hash(seed) > 0.32 {
                        continue;
                    }
                    let y = top + 0.012 + r as f32 * (0.8 - top - 0.02) / rows.max(1) as f32;
                    let wx = x0 + bw * (0.25 + 0.5 * hash(seed + 7));
                    let c = if hash(seed + 13) > 0.7 { rgb(120, 220, 255) } else { rgb(255, 170, 220) };
                    p.circle_filled(at(wx, y), 0.9 * unit.max(0.5), alpha(c, 0.6));
                }
            }
            // Water, with the city's light on it.
            gradient(p, Rect::from_min_max(at(0.0, 0.8), at(1.0, 1.0)), &[(0.0, rgb(24, 8, 34)), (1.0, rgb(6, 2, 8))]);
            for k in 0..14 {
                let y = 0.82 + k as f32 * 0.013;
                let shift = (t * 0.3 + k as f32).sin() * 0.02;
                let half = 0.22 - k as f32 * 0.012;
                p.line_segment([at(0.5 - half + shift, y), at(0.5 + half + shift, y)], Stroke::new(1.2 * unit, alpha(rgb(220, 120, 255), 0.22)));
            }
        }
        // Aurora: green and violet curtains over a night sky.
        1 => {
            gradient(p, rect, &[(0.0, rgb(2, 6, 18)), (0.6, rgb(6, 20, 36)), (1.0, rgb(4, 10, 16))]);
            stars(p, rect, 140, 0.8, 21, time, unit);
            for (k, c) in [(0.0, rgb(60, 255, 170)), (1.0, rgb(80, 200, 255)), (2.0, rgb(170, 100, 255))] {
                let base = 0.32 + k * 0.08;
                ribbon(p, rect, alpha(c, 0.55 - k * 0.1), h * 0.16, |x| {
                    rect.top() + h * (base + 0.06 * (x * 7.0 + t * 0.15 + k).sin() + 0.03 * (x * 17.0 - t * 0.1).sin())
                });
            }
            let ground = [at(0.0, 0.86), at(0.2, 0.82), at(0.42, 0.85), at(0.65, 0.8), at(0.85, 0.84), at(1.0, 0.82)];
            silhouette(p, rect, rgb(2, 6, 10), &ground);
        }
        // Ember: embers rising from a low fire.
        2 => {
            gradient(p, rect, &[(0.0, rgb(10, 5, 4)), (0.6, rgb(28, 10, 6)), (1.0, rgb(70, 22, 8))]);
            glow(p, at(0.5, 1.05), vec2(w * 0.7, h * 0.45), alpha(rgb(255, 110, 30), 0.45));
            glow(p, at(0.2, 1.0), vec2(w * 0.3, h * 0.2), alpha(rgb(255, 70, 20), 0.3));
            for k in 0..110 {
                let speed = 0.02 + hash(70 + k) * 0.04;
                let y = 1.0 - ((hash(80 + k) + t * speed) % 1.0);
                let x = hash(90 + k) + 0.02 * (t * 0.5 + k as f32).sin();
                let life = y.powf(0.7);
                let c = mix(rgb(255, 210, 90), rgb(255, 80, 20), hash(100 + k));
                p.circle_filled(at(x % 1.0, y), (0.8 + hash(110 + k) * 1.6) * unit, alpha(c, 0.75 * life));
            }
        }
        // Deep Ocean: light from above, bubbles rising.
        3 => {
            gradient(p, rect, &[(0.0, rgb(10, 50, 80)), (0.45, rgb(6, 24, 44)), (1.0, rgb(2, 6, 14))]);
            for k in 0..7 {
                let x = 0.1 + k as f32 * 0.14 + 0.02 * (t * 0.2 + k as f32).sin();
                let spread = 0.05 + hash(40 + k) * 0.06;
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(at(x - 0.01, 0.0), alpha(rgb(140, 220, 255), 0.14));
                mesh.colored_vertex(at(x + 0.01, 0.0), alpha(rgb(140, 220, 255), 0.14));
                mesh.colored_vertex(at(x + spread, 0.85), Color32::TRANSPARENT);
                mesh.colored_vertex(at(x - spread, 0.85), Color32::TRANSPARENT);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(egui::Shape::mesh(mesh));
            }
            for k in 0..60 {
                let y = 1.0 - ((hash(500 + k) + t * (0.01 + hash(510 + k) * 0.02)) % 1.0);
                let x = hash(520 + k) + 0.01 * (t + k as f32).sin();
                p.circle_stroke(at(x, y), (1.0 + hash(530 + k) * 3.0) * unit, Stroke::new(0.8 * unit, alpha(rgb(170, 230, 255), 0.35)));
            }
            let floor = [at(0.0, 0.92), at(0.3, 0.88), at(0.55, 0.93), at(0.8, 0.89), at(1.0, 0.92)];
            silhouette(p, rect, rgb(2, 8, 14), &floor);
        }
        // Neon Grid: a striped sun on a glowing grid.
        4 => {
            gradient(p, rect, &[(0.0, rgb(8, 2, 24)), (0.5, rgb(40, 8, 60)), (0.62, rgb(80, 14, 70)), (0.62, rgb(10, 2, 24)), (1.0, rgb(4, 0, 12))]);
            stars(p, rect, 70, 0.45, 41, time, unit);
            let sun = at(0.5, 0.52);
            let r = h.min(w) * 0.17;
            glow(p, sun, vec2(r * 2.2, r * 2.2), alpha(rgb(255, 60, 172), 0.3));
            // The sun as horizontal slices, cut by gaps lower down.
            let slices = 22;
            for s in 0..slices {
                let y0 = -r + 2.0 * r * s as f32 / slices as f32;
                let y1 = y0 + 2.0 * r / slices as f32;
                let gap = if y0 > 0.0 { (y0 / r) * (2.0 * r / slices as f32) * 0.8 } else { 0.0 };
                let ym = (y0 + y1) / 2.0;
                let half = (r * r - ym * ym).max(0.0).sqrt();
                let c = mix(rgb(200, 150, 80), rgb(190, 40, 120), (y0 + r) / (2.0 * r));
                let band = Rect::from_min_max(pos2(sun.x - half, sun.y + y0 + gap), pos2(sun.x + half, sun.y + y1));
                if band.height() > 0.0 && sun.y + y0 < at(0.0, 0.62).y {
                    p.rect_filled(band, 0.0, c);
                }
            }
            // The grid, in perspective.
            let horizon = 0.62;
            let ink = Stroke::new(1.2 * unit, alpha(rgb(255, 60, 200), 0.55));
            for k in 0..14 {
                let z = ((k as f32 + (t * 0.4) % 1.0) / 14.0).powf(2.2);
                let y = horizon + (1.0 - horizon) * z;
                p.line_segment([at(0.0, y), at(1.0, y)], ink);
            }
            for k in -12..=12 {
                let x = 0.5 + k as f32 * 0.035;
                p.line_segment([at(x, horizon), at(0.5 + k as f32 * 0.16, 1.0)], ink);
            }
        }
        // Forest Mist: hills of pines fading into mist.
        5 => {
            gradient(p, rect, &[(0.0, rgb(16, 30, 30)), (0.5, rgb(30, 50, 44)), (1.0, rgb(6, 14, 10))]);
            glow(p, at(0.7, 0.3), vec2(w * 0.25, h * 0.25), alpha(rgb(220, 240, 210), 0.15));
            for layer in 0..4 {
                let base = 0.5 + layer as f32 * 0.12;
                let c = mix(rgb(52, 80, 70), rgb(6, 16, 10), layer as f32 / 3.0);
                let mut pts = Vec::new();
                let trees = 26 + layer * 6;
                for k in 0..=trees {
                    let x = k as f32 / trees as f32;
                    let ground = base + 0.03 * (x * 6.0 + layer as f32).sin();
                    let tall = 0.05 + hash(700 + layer * 100 + k) * 0.08;
                    pts.push(at(x - 0.5 / trees as f32, ground));
                    pts.push(at(x, ground - tall));
                }
                pts.push(at(1.0, base));
                silhouette(p, rect, c, &pts);
                glow(p, at(0.3 + 0.4 * (t * 0.03 + layer as f32).sin().abs(), base + 0.02), vec2(w * 0.5, h * 0.06), alpha(rgb(200, 220, 210), 0.1));
            }
        }
        // Carbon: fine diagonal weave and one soft light.
        6 => {
            gradient(p, rect, &[(0.0, rgb(22, 22, 26)), (1.0, rgb(8, 8, 10))]);
            let step = 14.0 * unit.max(0.5);
            let ink = Stroke::new(1.0_f32, Color32::from_white_alpha(7));
            let mut x = rect.left() - h;
            while x < rect.right() {
                p.line_segment([pos2(x, rect.bottom()), pos2(x + h, rect.top())], ink);
                x += step;
            }
            glow(p, at(0.85, 0.15), vec2(w * 0.45, h * 0.45), alpha(rgb(255, 255, 255), 0.06));
            glow(p, at(0.1, 0.95), vec2(w * 0.4, h * 0.3), alpha(rgb(120, 130, 150), 0.08));
            p.line_segment([at(0.0, 0.88), at(1.0, 0.7)], Stroke::new(1.5 * unit, Color32::from_white_alpha(18)));
        }
        // Sakura Dusk: a pale moon, falling petals.
        7 => {
            gradient(p, rect, &[(0.0, rgb(26, 12, 40)), (0.55, rgb(70, 26, 70)), (1.0, rgb(30, 10, 24))]);
            stars(p, rect, 50, 0.4, 61, time, unit);
            let moon = at(0.75, 0.25);
            glow(p, moon, vec2(h * 0.3, h * 0.3), alpha(rgb(255, 200, 230), 0.25));
            p.circle_filled(moon, h * 0.07, rgb(255, 232, 240));
            let branch = [at(0.0, 0.12), at(0.12, 0.16), at(0.24, 0.14), at(0.34, 0.2)];
            p.add(egui::Shape::line(branch.to_vec(), Stroke::new(3.0 * unit, rgb(30, 10, 20))));
            for k in 0..90 {
                let fall = (hash(800 + k) + t * (0.01 + hash(810 + k) * 0.02)) % 1.0;
                let x = (hash(820 + k) + 0.05 * (t * 0.3 + k as f32).sin() + fall * 0.1) % 1.0;
                let c = mix(rgb(255, 170, 200), rgb(255, 220, 235), hash(830 + k));
                let r = (1.5 + hash(840 + k) * 2.0) * unit;
                let pos = at(x, fall);
                let a = t * 0.8 + k as f32;
                let d = vec2(a.cos(), a.sin()) * r * 0.6;
                p.add(egui::Shape::convex_polygon(vec![pos + d, pos + vec2(-d.y, d.x) * 0.5, pos - d, pos - vec2(-d.y, d.x) * 0.5], alpha(c, 0.7), Stroke::NONE));
            }
            let hills = [at(0.0, 0.9), at(0.25, 0.85), at(0.5, 0.9), at(0.75, 0.86), at(1.0, 0.9)];
            silhouette(p, rect, rgb(20, 6, 18), &hills);
        }
        // Glacier: pale peaks, drifting snow.
        8 => {
            gradient(p, rect, &[(0.0, rgb(14, 26, 44)), (0.6, rgb(40, 64, 90)), (1.0, rgb(12, 20, 30))]);
            stars(p, rect, 40, 0.3, 81, time, unit);
            for (layer, c) in [(0, rgb(70, 100, 130)), (1, rgb(40, 62, 86)), (2, rgb(18, 30, 44))] {
                let base = 0.72 + layer as f32 * 0.09;
                let peaks = 5 + layer * 2;
                let mut pts = vec![at(0.0, base)];
                for k in 0..peaks {
                    let x0 = k as f32 / peaks as f32;
                    let x1 = (k + 1) as f32 / peaks as f32;
                    let top = base - 0.12 - hash(950 + layer as u32 * 20 + k as u32) * 0.2 / (layer as f32 + 1.0);
                    pts.push(at((x0 + x1) / 2.0, top));
                    pts.push(at(x1, base - 0.02));
                }
                silhouette(p, rect, c, &pts);
                // Snow caps as light edges.
                if layer == 0 {
                    p.add(egui::Shape::line(pts.clone(), Stroke::new(1.5 * unit, alpha(rgb(220, 240, 255), 0.4))));
                }
            }
            for k in 0..80 {
                let y = (hash(1000 + k) + t * 0.02 * (0.5 + hash(1010 + k))) % 1.0;
                let x = (hash(1020 + k) + 0.03 * (t * 0.4 + k as f32).sin()) % 1.0;
                p.circle_filled(at(x, y), (0.6 + hash(1030 + k)) * unit, Color32::from_white_alpha(110));
            }
        }
        // Solar Flare: a great sun's rim and its arcs.
        _ => {
            gradient(p, rect, &[(0.0, rgb(10, 2, 2)), (0.7, rgb(40, 8, 4)), (1.0, rgb(80, 20, 6))]);
            let c = at(0.5, 1.55);
            let r = w.max(h) * 0.9;
            glow(p, c, vec2(r * 1.25, r * 1.25), alpha(rgb(255, 120, 20), 0.5));
            p.circle_filled(c, r, rgb(150, 40, 8));
            p.circle_stroke(c, r, Stroke::new(3.0 * unit, alpha(rgb(255, 210, 80), 0.9)));
            for k in 0..9 {
                let a = -std::f32::consts::PI / 2.0 + (k as f32 - 4.0) * 0.09 + 0.01 * (t * 0.3 + k as f32).sin();
                let start = c + vec2(a.cos(), a.sin()) * r;
                let out = vec2(a.cos(), a.sin());
                let side = vec2(-out.y, out.x);
                let height = (0.05 + hash(1100 + k) * 0.1) * h;
                let span = (0.02 + hash(1110 + k) * 0.04) * w;
                let pts: Vec<Pos2> = (0..=16)
                    .map(|s| {
                        let u = s as f32 / 16.0;
                        start + side * (u * span) + out * ((u * std::f32::consts::PI).sin() * height)
                    })
                    .collect();
                p.add(egui::Shape::line(pts, Stroke::new(2.0 * unit, alpha(rgb(255, 200, 80), 0.55))));
            }
            stars(p, rect, 40, 0.5, 91, time, unit);
        }
    }
    // A gentle darkening at the edges, so content in front reads.
    let edge = alpha(Color32::BLACK, 0.35);
    gradient(p, Rect::from_min_max(rect.left_top(), pos2(rect.right(), rect.top() + h * 0.12)), &[(0.0, edge), (1.0, Color32::TRANSPARENT)]);
    gradient(p, Rect::from_min_max(pos2(rect.left(), rect.bottom() - h * 0.12), rect.right_bottom()), &[(0.0, Color32::TRANSPARENT), (1.0, edge)]);
}

/// The same art for a thin, wide strip (a banner).
pub fn paint_banner(p: &egui::Painter, rect: Rect, index: usize, time: f64) {
    // Painted for a taller rect and shown through the strip, so its scene
    // keeps its proportions: the strip shows the band where most scenes
    // have their horizon (about 55 % to 85 % down).
    let tall = (rect.height() / 0.3).max(rect.height());
    let scene = Rect::from_min_size(pos2(rect.left(), rect.top() - tall * 0.55), vec2(rect.width(), tall));
    paint_background(&p.with_clip_rect(rect.intersect(p.clip_rect())), scene, index, time);
}

#[cfg(test)]
mod tests {
    use super::THEMES;

    #[test]
    fn ten_themes_with_names_of_their_own() {
        assert_eq!(THEMES.len(), 10);
        let mut names: Vec<&str> = THEMES.iter().map(|t| t.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 10);
        assert_eq!(THEMES[0].name, "Night Coast");
    }

    #[test]
    fn text_stands_out_from_panels() {
        let light = |c: eframe::egui::Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        for t in &THEMES {
            assert!(light(t.text) > light(t.panel_hi) + 300, "{}", t.name);
        }
    }
}
