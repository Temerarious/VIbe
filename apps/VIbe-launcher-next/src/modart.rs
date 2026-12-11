//! A picture for a mod that brings none, drawn from what it says it does:
//! a motif picked by the words of its name and description, on a gradient
//! whose colors come from its name (the same mod always gets the same
//! picture), with its initials in a corner. Painted, no files.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

/// The motif for a mod, by the words in its name and description.
pub fn motif_name(name: &str, about: &str) -> &'static str {
    let text = format!("{name} {about}").to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let any = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let starts = |list: &[&str]| words.iter().any(|w| list.iter().any(|s| w.starts_with(s)));
    if any(&["trainer", "trainers", "cheat", "cheats", "tool", "tools", "toolkit", "editor", "utility"]) {
        "wrench"
    } else if any(&["camera", "cam", "fov", "photo", "photomode"]) {
        "camera"
    } else if any(&["car", "cars", "vehicle", "vehicles", "handling", "traffic", "drive", "driving", "bike", "bikes"]) {
        "car"
    } else if any(&["weather", "rain", "snow", "cloud", "clouds", "fog", "storm"]) {
        "cloud"
    } else if any(&["weapon", "weapons", "combat", "gun", "guns", "aim", "recoil"]) {
        "crosshair"
    } else if any(&["audio", "sound", "sounds", "music", "radio", "sfx"]) {
        "note"
    } else if any(&["fps", "performance", "speed", "boost", "lag", "stutter"]) || starts(&["optimi", "perform"]) {
        "gauge"
    } else if any(&["texture", "textures", "model", "models", "skin", "skins", "mesh", "hd"]) {
        "layers"
    } else if any(&["graphics", "shader", "shaders", "reshade", "visual", "visuals", "lighting", "light", "lights", "color", "colors", "colour", "enb", "hdr"]) {
        "sun"
    } else if any(&["ui", "hud", "menu", "menus", "map", "minimap", "interface", "radar"]) {
        "window"
    } else {
        "puzzle"
    }
}

/// A stable hash of the name.
fn hash(s: &str) -> u32 {
    s.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

fn hsv(h: f32, s: f32, v: f32) -> Color32 {
    egui::ecolor::Hsva::new(h.rem_euclid(1.0), s, v, 1.0).into()
}

fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    match words.as_slice() {
        [] => "?".into(),
        [one] => one.chars().take(2).collect::<String>().to_uppercase(),
        many => many.iter().take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase(),
    }
}

/// The outline of a rect with rounded corners, as points.
fn rounded(rect: Rect, r: f32) -> Vec<Pos2> {
    let mut pts = Vec::new();
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    for (c, start) in corners {
        for k in 0..=6 {
            let a = (start + 90.0 * k as f32 / 6.0).to_radians();
            pts.push(c + vec2(a.cos(), a.sin()) * r);
        }
    }
    pts
}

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
    fn line(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        for q in &pts {
            self.p.circle_filled(*q, self.stroke.width / 2.0, self.stroke.color);
        }
        self.p.add(egui::Shape::line(pts, self.stroke));
    }
    fn closed(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        for q in &pts {
            self.p.circle_filled(*q, self.stroke.width / 2.0, self.stroke.color);
        }
        self.p.add(egui::Shape::closed_line(pts, self.stroke));
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.at(x, y), r * self.s, self.stroke);
    }
    fn disc(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.at(x, y), r * self.s, self.stroke.color);
    }
    fn rrect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) {
        self.p.rect_stroke(Rect::from_min_max(self.at(x0, y0), self.at(x1, y1)), r * self.s, self.stroke, egui::StrokeKind::Middle);
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, from: f32, to: f32) {
        let pts: Vec<(f32, f32)> = (0..=24)
            .map(|k| {
                let a = from + (to - from) * k as f32 / 24.0;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.line(&pts);
    }
}

fn motif(pen: &Pen, which: &str) {
    use std::f32::consts::{PI, TAU};
    match which {
        "sun" => {
            pen.circle(0.0, 0.0, 0.36);
            for k in 0..8 {
                let a = TAU * k as f32 / 8.0;
                pen.line(&[(0.55 * a.cos(), 0.55 * a.sin()), (0.8 * a.cos(), 0.8 * a.sin())]);
            }
        }
        "camera" => {
            pen.closed(&[(-0.8, -0.38), (-0.36, -0.38), (-0.24, -0.58), (0.24, -0.58), (0.36, -0.38), (0.8, -0.38), (0.8, 0.6), (-0.8, 0.6)]);
            pen.circle(0.0, 0.1, 0.3);
            pen.disc(0.58, -0.2, 0.06);
        }
        "car" => {
            pen.closed(&[(-0.86, 0.3), (-0.86, 0.02), (-0.6, -0.04), (-0.36, -0.4), (0.32, -0.4), (0.58, -0.04), (0.86, 0.04), (0.86, 0.3)]);
            pen.line(&[(-0.3, -0.04), (0.5, -0.04)]);
            pen.line(&[(0.04, -0.4), (0.04, -0.04)]);
            pen.circle(-0.48, 0.34, 0.17);
            pen.circle(0.48, 0.34, 0.17);
        }
        "window" => {
            pen.rrect(-0.82, -0.62, 0.82, 0.62, 0.1);
            pen.line(&[(-0.82, -0.32), (0.82, -0.32)]);
            for x in [-0.66, -0.52, -0.38] {
                pen.disc(x, -0.47, 0.04);
            }
            // A map pin inside.
            let pin: Vec<(f32, f32)> = (0..=20)
                .map(|k| {
                    let a = PI * 0.8 + (PI * 1.4) * k as f32 / 20.0;
                    (0.22 * a.cos(), 0.0 + 0.22 * a.sin())
                })
                .collect();
            let mut path = pin.clone();
            path.push((0.0, 0.46));
            pen.closed(&path);
            pen.circle(0.0, 0.0, 0.07);
        }
        "note" => {
            pen.line(&[(-0.2, 0.42), (-0.2, -0.62), (0.56, -0.78), (0.56, 0.26)]);
            pen.line(&[(-0.2, -0.36), (0.56, -0.52)]);
            pen.disc(-0.38, 0.44, 0.2);
            pen.disc(0.38, 0.28, 0.2);
        }
        "gauge" => {
            pen.arc(0.0, 0.2, 0.78, PI, TAU);
            for k in 0..=6 {
                let a = PI + PI * k as f32 / 6.0;
                pen.line(&[(0.62 * a.cos(), 0.2 + 0.62 * a.sin()), (0.72 * a.cos(), 0.2 + 0.72 * a.sin())]);
            }
            let a = PI * 1.72;
            pen.line(&[(0.0, 0.2), (0.55 * a.cos(), 0.2 + 0.55 * a.sin())]);
            pen.disc(0.0, 0.2, 0.08);
            pen.line(&[(-0.78, 0.2), (0.78, 0.2)]);
        }
        "cloud" => {
            pen.arc(-0.38, 0.12, 0.3, PI * 0.5, PI * 1.5);
            pen.arc(-0.06, -0.14, 0.36, PI * 1.05, PI * 1.85);
            pen.arc(0.4, 0.04, 0.38, PI * 1.35, PI * 2.5);
            pen.line(&[(-0.38, 0.42), (0.4, 0.42)]);
            for x in [-0.3, 0.0, 0.3] {
                pen.line(&[(x, 0.62), (x - 0.08, 0.8)]);
            }
        }
        "crosshair" => {
            pen.circle(0.0, 0.0, 0.56);
            pen.circle(0.0, 0.0, 0.18);
            pen.line(&[(0.0, -0.86), (0.0, -0.36)]);
            pen.line(&[(0.0, 0.36), (0.0, 0.86)]);
            pen.line(&[(-0.86, 0.0), (-0.36, 0.0)]);
            pen.line(&[(0.36, 0.0), (0.86, 0.0)]);
        }
        "wrench" => {
            // A handle at an angle, and an open ring at its top.
            let u = vec2(1.0, -1.0).normalized();
            let n = vec2(-u.y, u.x);
            let (a, b, w) = (u * -0.72, u * 0.22, 0.12);
            let side = |v: Vec2, s: f32| (v.x + n.x * s, v.y + n.y * s);
            pen.line(&[side(b, w), side(a, w), side(a, -w), side(b, -w)]);
            let c = u * 0.48;
            let toward = (-u).y.atan2((-u).x);
            pen.arc(c.x, c.y, 0.3, toward + 0.42, toward + TAU - 0.42 - 1.6);
            pen.arc(c.x, c.y, 0.3, toward + TAU - 0.42 - 0.9, toward + TAU - 0.42);
        }
        "layers" => {
            for (k, y) in [(0, -0.3), (1, 0.0), (2, 0.3)] {
                let pts = [(0.0, y - 0.32), (0.78, y), (0.0, y + 0.32), (-0.78, y)];
                if k == 0 {
                    pen.closed(&pts);
                } else {
                    pen.line(&[(-0.78, y), (0.0, y + 0.32), (0.78, y)]);
                }
            }
        }
        _ => {
            // A puzzle piece: a square with a knob on top and on the right.
            let knob = |cx: f32, cy: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
                (0..=14).map(|k| {
                    let a = from + (to - from) * k as f32 / 14.0;
                    (cx + 0.21 * a.cos(), cy + 0.21 * a.sin())
                }).collect()
            };
            let mut pts = vec![(-0.6, -0.5)];
            pts.extend(knob(0.0, -0.64, 2.42, TAU + 0.72));
            pts.push((0.6, -0.5));
            pts.extend(knob(0.74, 0.0, -2.29, 2.29));
            pts.push((0.6, 0.6));
            pts.push((-0.6, 0.6));
            pen.closed(&pts);
        }
    }
}

/// The picture for a mod named `name` that says `about`, filling `rect`.
pub fn paint(p: &egui::Painter, rect: Rect, name: &str, about: &str) {
    let p = &p.with_clip_rect(rect.intersect(p.clip_rect()));
    let h = hash(name);
    let hue = (h % 360) as f32 / 360.0;
    let top = hsv(hue, 0.62, 0.5);
    let bottom = hsv(hue + 0.12, 0.75, 0.2);
    let radius = (rect.width().min(rect.height()) * 0.08).clamp(4.0, 14.0);
    // The gradient, as a fan over the rounded outline.
    let outline = rounded(rect, radius);
    let mut mesh = egui::Mesh::default();
    let shade = |y: f32| {
        let t = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color32::from_rgb(f(top.r(), bottom.r()), f(top.g(), bottom.g()), f(top.b(), bottom.b()))
    };
    mesh.colored_vertex(rect.center(), shade(rect.center().y));
    for q in &outline {
        mesh.colored_vertex(*q, shade(q.y));
    }
    let n = outline.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
    // A faint pattern: dots, or rings, by the name.
    let inner = rect.shrink(radius);
    let side = rect.width().min(rect.height());
    let step = (side / 9.0).max(6.0);
    if h & 1 == 0 {
        let mut y = inner.top() + step / 2.0;
        while y < inner.bottom() {
            let mut x = inner.left() + step / 2.0;
            while x < inner.right() {
                p.circle_filled(pos2(x, y), (side / 160.0).max(0.8), Color32::from_white_alpha(22));
                x += step;
            }
            y += step;
        }
    } else {
        let c = pos2(rect.right(), rect.top());
        for k in 1..8 {
            p.circle_stroke(c, k as f32 * side * 0.16, Stroke::new((side / 140.0).max(0.8), Color32::from_white_alpha(16)));
        }
    }
    // A soft light behind the motif.
    let glow_c = rect.center() - vec2(0.0, rect.height() * 0.04);
    let mut glow = egui::Mesh::default();
    glow.colored_vertex(glow_c, Color32::from_white_alpha(36));
    for k in 0..32 {
        let a = std::f32::consts::TAU * k as f32 / 32.0;
        glow.colored_vertex(glow_c + vec2(a.cos(), a.sin()) * side * 0.42, Color32::TRANSPARENT);
    }
    for k in 0..32 {
        glow.add_triangle(0, 1 + k, 1 + (k + 1) % 32);
    }
    p.add(egui::Shape::mesh(glow));
    let s = side * 0.26;
    let pen = Pen { p, c: glow_c, s, stroke: Stroke::new((side / 30.0).max(1.2), Color32::from_white_alpha(235)) };
    motif(&pen, motif_name(name, about));
    // The initials, small in the bottom-left corner.
    let font = egui::FontId::proportional((side * 0.12).clamp(9.0, 20.0));
    let at = pos2(rect.left() + radius * 0.9 + 2.0, rect.bottom() - radius * 0.9 - 2.0);
    p.text(at, egui::Align2::LEFT_BOTTOM, initials(name), font, Color32::from_white_alpha(200));
}

#[cfg(test)]
mod tests {
    use super::{initials, motif_name};

    #[test]
    fn the_motif_follows_what_the_mod_says_it_does() {
        assert_eq!(motif_name("Better Handling", "realistic vehicle physics"), "car");
        assert_eq!(motif_name("ReShade preset", "cinematic colors"), "sun");
        assert_eq!(motif_name("Free Camera", ""), "camera");
        assert_eq!(motif_name("Minimap tweaks", "a cleaner HUD"), "window");
        assert_eq!(motif_name("Radio Plus", "more music stations"), "note");
        assert_eq!(motif_name("FPS Boost", "optimized streaming"), "gauge");
        assert_eq!(motif_name("Real Weather", "rain and snow"), "cloud");
        assert_eq!(motif_name("No Recoil", "weapon tuning"), "crosshair");
        assert_eq!(motif_name("Simple Trainer", "a menu of cheats"), "wrench");
        assert_eq!(motif_name("HD Skins", "new textures"), "layers");
        assert_eq!(motif_name("Something", "does a thing"), "puzzle");
        // Words, not parts of words: "build" holds "ui" but is not about it.
        assert_eq!(motif_name("Quick build", ""), "puzzle");
    }

    #[test]
    fn initials_are_short() {
        assert_eq!(initials("Better Handling"), "BH");
        assert_eq!(initials("reshade"), "RE");
        assert_eq!(initials(""), "?");
    }
}
