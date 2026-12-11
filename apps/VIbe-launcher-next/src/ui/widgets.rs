//! The launcher's own widgets: tab strips, cards and buttons with centred
//! lettering, all of them reachable with the keyboard and a controller
//! (each takes focus, and Enter or the controller's accept button presses
//! the focused one).

use eframe::egui;

pub use crate::icons::Icon;
use crate::theme::Theme;

/// A strip of tabs as a game's menu has them: equal cells, centred in the
/// width given, the chosen one lit with the accent beneath it. Returns the
/// tab pressed.
pub fn tab_strip<T: Copy + PartialEq>(ui: &mut egui::Ui, t: &Theme, tabs: &[(T, &str)], chosen: T, cell_w: f32) -> Option<T> {
    let mut picked = None;
    let total = cell_w * tabs.len() as f32 + 8.0 * (tabs.len().saturating_sub(1)) as f32;
    let room = ((ui.available_width() - total) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(room);
        ui.spacing_mut().item_spacing.x = 8.0;
        for (tab, label) in tabs {
            let on = *tab == chosen;
            let (rect, r) = ui.allocate_exact_size(egui::vec2(cell_w, 40.0), egui::Sense::click());
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, *label));
            let fill = if on {
                t.panel_hi
            } else if r.hovered() || r.has_focus() {
                t.panel.gamma_multiply(1.3)
            } else {
                t.panel.gamma_multiply(0.85)
            };
            let p = ui.painter();
            p.rect_filled(rect, 10.0, fill);
            if on {
                let bar = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom() - 3.0), egui::vec2(rect.width() * 0.5, 4.0));
                p.rect_filled(bar, 2.0, t.accent);
            }
            focus_ring(ui, &r, rect, t);
            let color = if on { t.text } else { t.weak };
            p.text(rect.center() - egui::vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(16.0), color);
            if r.clicked() {
                picked = Some(*tab);
            }
        }
    });
    picked
}

/// The ring a focused widget wears, so the controller's place is always seen.
pub fn focus_ring(ui: &egui::Ui, r: &egui::Response, rect: egui::Rect, t: &Theme) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect.expand(3.0), 12.0, egui::Stroke::new(2.5_f32, t.text), egui::StrokeKind::Outside);
        ui.painter().rect_stroke(rect.expand(6.0), 14.0, egui::Stroke::new(3.0_f32, t.accent.gamma_multiply(0.5)), egui::StrokeKind::Outside);
    }
}

/// A button of the launcher: rounded, its icon and lettering centred as one,
/// in `fill` (the accent, green for start and download, or the panel's).
pub fn action(ui: &mut egui::Ui, t: &Theme, icon: Option<Icon>, label: &str, size: egui::Vec2, fill: egui::Color32) -> egui::Response {
    action_enabled(ui, t, icon, label, size, fill, true)
}

pub fn action_enabled(ui: &mut egui::Ui, t: &Theme, icon: Option<Icon>, label: &str, size: egui::Vec2, fill: egui::Color32, enabled: bool) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(size, sense);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let lit = r.hovered() || r.has_focus();
    let fill = match (enabled, lit) {
        (false, _) => fill.gamma_multiply(0.35),
        (true, true) => brighten(fill, 1.18),
        (true, false) => fill,
    };
    let p = ui.painter();
    p.rect_filled(rect, rect.height().min(24.0) * 0.4, fill);
    focus_ring(ui, &r, rect, t);
    let text_color = if enabled { egui::Color32::WHITE } else { egui::Color32::from_gray(150) };
    let font = egui::FontId::proportional((size.y * 0.38).clamp(13.0, 20.0));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_color);
    let icon_side = if icon.is_some() { (size.y * 0.5).min(22.0) } else { 0.0 };
    let gap = if icon.is_some() && !label.is_empty() { 8.0 } else { 0.0 };
    let whole = icon_side + gap + galley.size().x;
    let left = rect.center().x - whole / 2.0;
    if let Some(icon) = icon {
        let at = egui::Rect::from_center_size(egui::pos2(left + icon_side / 2.0, rect.center().y), egui::vec2(icon_side, icon_side));
        crate::icons::paint(p, at, icon, text_color);
    }
    let text_at = egui::pos2(left + icon_side + gap, rect.center().y - galley.size().y / 2.0);
    p.galley(text_at, galley, text_color);
    if enabled { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r }
}

/// A colour made lighter by `k`, keeping its alpha.
pub fn brighten(c: egui::Color32, k: f32) -> egui::Color32 {
    let f = |v: u8| ((v as f32 * k).min(255.0)) as u8;
    egui::Color32::from_rgba_unmultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

/// A card: a rounded panel a little lighter than the page, with a soft edge.
pub fn card(t: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(t.panel.gamma_multiply(0.94))
        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(18)))
        .corner_radius(14.0)
        .inner_margin(16.0)
}

/// A page's own panel over the background.
pub fn sheet(t: &Theme) -> egui::Frame {
    egui::Frame::new().fill(t.bg.gamma_multiply(0.94)).corner_radius(18.0).inner_margin(egui::Margin::symmetric(22, 18))
}

/// A heading inside a page, with an optional line of what it is.
pub fn heading(ui: &mut egui::Ui, t: &Theme, title: &str, about: &str) {
    ui.label(egui::RichText::new(title).size(20.0).strong().color(t.text));
    if !about.is_empty() {
        ui.label(egui::RichText::new(about).color(t.weak));
    }
    ui.add_space(6.0);
}

/// A line of settings as a game's options menu shows them: the name on the
/// left, the control on the right, the line lit while hovered or focused.
pub fn option_row(ui: &mut egui::Ui, t: &Theme, name: &str, about: &str, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    let mut changed = false;
    let row = egui::Frame::new().corner_radius(10.0).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            // The names in one column, the controls lined up in the next.
            let name_w = (ui.available_width() * 0.42).clamp(200.0, 380.0);
            let start = ui.cursor().left();
            let l = ui.add(egui::Label::new(egui::RichText::new(name).size(15.5).color(t.text)).truncate());
            if !about.is_empty() {
                l.on_hover_text(about);
            }
            ui.add_space((start + name_w - ui.cursor().left()).max(8.0));
            changed = add(ui);
        });
    });
    if row.response.hovered() || row.response.contains_pointer() {
        ui.painter().rect_filled(row.response.rect, 10.0, egui::Color32::from_white_alpha(8));
    }
    changed
}

/// A choice shown as `◀ value ▶`, as a game's menu has it: the arrows (and
/// left and right on the focused control) step through the choices.
pub fn stepper<T: PartialEq + Copy>(ui: &mut egui::Ui, t: &Theme, id: impl std::hash::Hash, value: &mut T, options: &[(T, &str)]) -> bool {
    let at = options.iter().position(|(v, _)| *v == *value).unwrap_or(0);
    let mut to = at;
    let w = 320.0;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, 32.0), egui::Sense::click());
    let _ = egui::Id::new(id);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, options.get(at).map_or("", |o| o.1)));
    let p = ui.painter();
    p.rect_filled(rect, 8.0, if r.hovered() || r.has_focus() { t.panel_hi } else { t.panel });
    focus_ring(ui, &r, rect, t);
    let left = egui::Rect::from_min_size(rect.min, egui::vec2(34.0, rect.height()));
    let right = egui::Rect::from_min_size(egui::pos2(rect.right() - 34.0, rect.top()), egui::vec2(34.0, rect.height()));
    let can_left = at > 0;
    let can_right = at + 1 < options.len();
    let arrow = |rc: egui::Rect, dir: f32, on: bool| {
        let c = rc.center();
        let col = if on { t.text } else { t.weak.gamma_multiply(0.4) };
        let pts = vec![c + egui::vec2(-4.0 * dir, -6.0), c + egui::vec2(4.0 * dir, 0.0), c + egui::vec2(-4.0 * dir, 6.0)];
        p.add(egui::Shape::line(pts, egui::Stroke::new(2.2_f32, col)));
    };
    arrow(left, -1.0, can_left);
    arrow(right, 1.0, can_right);
    if let Some((_, label)) = options.get(at) {
        // Smaller lettering for a long choice, so it stays between the arrows.
        let room = w - 80.0;
        let mut size = 15.0;
        let mut g = p.layout_no_wrap((*label).to_owned(), egui::FontId::proportional(size), t.text);
        while g.size().x > room && size > 10.5 {
            size -= 0.5;
            g = p.layout_no_wrap((*label).to_owned(), egui::FontId::proportional(size), t.text);
        }
        p.galley(rect.center() - g.size() / 2.0 - egui::vec2(0.0, 1.0), g, t.text);
    }
    // Dots for where it is among its choices.
    let n = options.len().min(12);
    if n > 1 {
        let y = rect.bottom() - 4.0;
        let span = (n as f32 - 1.0) * 7.0;
        for k in 0..n {
            let x = rect.center().x - span / 2.0 + k as f32 * 7.0;
            p.circle_filled(egui::pos2(x, y), 1.6, if k == at { t.accent } else { t.weak.gamma_multiply(0.4) });
        }
    }
    if r.clicked()
        && let Some(pos) = r.interact_pointer_pos()
    {
        if left.contains(pos) && can_left {
            to = at - 1;
        } else if right.contains(pos) && can_right {
            to = at + 1;
        } else if !left.contains(pos) && !right.contains(pos) {
            to = (at + 1) % options.len().max(1);
        }
    } else if r.clicked() {
        // Enter on the focused control: the next choice, round again.
        to = (at + 1) % options.len().max(1);
    }
    if r.has_focus() {
        // Left and right step the choice; up and down still move between rows.
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (l, rt) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
        if l && can_left {
            to = at - 1;
        }
        if rt && can_right {
            to = at + 1;
        }
    }
    if to != at
        && let Some((v, _)) = options.get(to)
    {
        *value = *v;
        return true;
    }
    false
}

/// A pill-shaped badge: a short word on a colour.
pub fn badge(ui: &mut egui::Ui, text: &str, fill: egui::Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(12.5), egui::Color32::WHITE);
    let size = galley.size() + egui::vec2(16.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, size.y / 2.0, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, egui::Color32::WHITE);
}

/// A thin bar for a share (0..1), rounded, in `color` over a dim track.
pub fn meter(ui: &mut egui::Ui, share: f32, width: f32, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, egui::Color32::from_white_alpha(20));
    let mut fill = rect;
    fill.set_width(rect.width() * share.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, 4.0, color);
}

/// A size in bytes as people read it.
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[u]) }
}
