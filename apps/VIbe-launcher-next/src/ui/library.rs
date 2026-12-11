//! The Library: a red "+ Add Library Folder" button centred at the top, the
//! titles on a wheel that turns from left to right like cards flipped
//! through (the chosen one large in the middle, so its art is always on
//! show), and beneath it the chosen title's name with Launch and Options (a
//! title's mods are in its options, on their Mods tab).

use eframe::egui;

use super::*;

/// The middle card's size; the others shrink with their distance from it.
const CARD: egui::Vec2 = egui::vec2(250.0, 334.0);

impl App {
    pub(super) fn library(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let t = self.theme();
        // The button at the top, and Rescan and hidden titles at the right.
        let top = ui.max_rect();
        ui.horizontal(|ui| {
            let w = 250.0;
            ui.add_space(((top.width() - w) / 2.0).max(0.0));
            if action(ui, t, Some(Icon::Plus), "Add Library Folder", egui::vec2(w, 42.0), t.accent).clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                if !self.s.library_dirs.contains(&p) {
                    self.s.library_dirs.push(p);
                }
                self.s.rescan();
                self.changed();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action(ui, t, Some(Icon::Refresh), "", egui::vec2(40.0, 36.0), t.panel_hi).on_hover_text("Look through the library folders again").clicked() {
                    self.s.rescan();
                    self.changed();
                }
                let hidden = self.s.titles.iter().filter(|x| x.hidden).count();
                if hidden > 0 {
                    let label = if self.show_hidden { "Hide hidden" } else { "Show hidden" };
                    if action(ui, t, None, &format!("{label} ({hidden})"), egui::vec2(150.0, 36.0), t.panel_hi).clicked() {
                        self.show_hidden = !self.show_hidden;
                    }
                }
            });
        });
        let visible: Vec<usize> = if self.show_hidden { (0..self.s.titles.len()).collect() } else { self.visible() };
        if visible.is_empty() {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
                crate::icons::paint(ui.painter(), r, Icon::Cartridge, t.weak);
                ui.add_space(10.0);
                ui.label(egui::RichText::new("No titles yet").size(24.0).color(t.text));
                ui.label(egui::RichText::new(
                    "Add a library folder: each folder in it that holds a title's program is a title. Your Vibe-Data's Games folder is one already.",
                ).color(t.weak));
            });
            return;
        }
        // Where the wheel stands: the chosen title, kept in range.
        let mut at = self.selected.and_then(|s| visible.iter().position(|&v| v == s)).unwrap_or(0);
        at = at.min(visible.len() - 1);
        self.selected = Some(visible[at]);
        // Keys turn it while nothing else has the keyboard.
        let nothing_focused = ui.memory(|m| m.focused().is_none());
        if nothing_focused && !ctx.wants_keyboard_input() {
            let (l, r) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
            if l {
                self.turn_wheel(-1);
            }
            if r {
                self.turn_wheel(1);
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.launch(visible[at]);
            }
            at = self.selected.and_then(|s| visible.iter().position(|&v| v == s)).unwrap_or(0);
        }
        // Eases to where it should be.
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let goal = at as f32;
        self.wheel += (goal - self.wheel) * (1.0 - (-dt * 12.0).exp());
        if (goal - self.wheel).abs() > 0.002 {
            ctx.request_repaint();
        } else {
            self.wheel = goal;
        }
        if self.s.wheel_at != at {
            self.s.wheel_at = at;
            self.dirty = true;
        }
        ui.add_space(8.0);
        let room = ui.available_rect_before_wrap();
        let wheel_h = (room.height() - 150.0).clamp(220.0, CARD.y + 40.0);
        let wheel = egui::Rect::from_min_size(room.min, egui::vec2(room.width(), wheel_h));
        let scale_all = (wheel_h - 30.0) / CARD.y;
        let response = ui.interact(wheel, egui::Id::new("wheel"), egui::Sense::click_and_drag());
        // The scroll wheel and dragging turn it too.
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta);
            let s = if scroll.x.abs() > scroll.y.abs() { -scroll.x } else { -scroll.y };
            if s.abs() > 18.0 {
                self.turn_wheel(if s > 0.0 { 1 } else { -1 });
            }
        }
        if response.drag_stopped() {
            let dx = response.drag_delta().x + ui.input(|i| i.pointer.velocity().x) * 0.1;
            let steps = (-dx / (CARD.x * 0.6)).round() as i32;
            if steps != 0 {
                self.turn_wheel(steps.clamp(-3, 3));
            }
        }
        let center = wheel.center();
        // Drawn from the far ones in, so the middle card lies on top.
        let mut order: Vec<usize> = (0..visible.len()).collect();
        order.sort_by(|a, b| {
            let da = (*a as f32 - self.wheel).abs();
            let db = (*b as f32 - self.wheel).abs();
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut clicked = None;
        for k in order {
            let d = k as f32 - self.wheel;
            if d.abs() > 4.5 {
                continue;
            }
            let s = (1.0 - 0.18 * d.abs()).max(0.45) * scale_all;
            let x = center.x + d.signum() * (d.abs().powf(0.85)) * CARD.x * 0.78 * scale_all;
            let size = CARD * s;
            let rect = egui::Rect::from_center_size(egui::pos2(x, center.y), size);
            let i = visible[k];
            let p = ui.painter().clone();
            // A soft shadow, then the art.
            p.rect_filled(rect.translate(egui::vec2(0.0, 10.0)).expand(6.0), 20.0, egui::Color32::from_black_alpha((90.0 * s) as u8));
            self.paint_cover(ctx, &p, rect, i, 16.0, t);
            let dim = (d.abs() * 0.32).min(0.75);
            if dim > 0.01 {
                p.rect_filled(rect, 16.0, egui::Color32::from_black_alpha((255.0 * dim) as u8));
            }
            if d.abs() < 0.5 {
                p.rect_stroke(rect.expand(3.0), 18.0, egui::Stroke::new(3.0_f32, t.accent), egui::StrokeKind::Outside);
                if self.running_job(i).is_some() {
                    let badge = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 10.0), egui::vec2(86.0, 24.0));
                    p.rect_filled(badge, 12.0, t.good);
                    p.text(badge.center(), egui::Align2::CENTER_CENTER, "Running", egui::FontId::proportional(13.0), egui::Color32::WHITE);
                }
            }
            if self.s.titles[i].hidden {
                p.text(rect.center_bottom() - egui::vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, "hidden", egui::FontId::proportional(13.0), t.weak);
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
                && rect.contains(pos)
            {
                clicked = Some((k, d.abs() < 0.5));
            }
        }
        // A click on a side card turns to it; on the middle one, its options.
        match clicked {
            Some((k, true)) => {
                self.editing = Some(visible[k]);
                self.title_tab = TitleTab::Graphics;
            }
            Some((k, false)) => {
                self.selected = Some(visible[k]);
            }
            None => {}
        }
        // The arrows at the wheel's ends.
        for (dir, side) in [(-1, wheel.left() + 30.0), (1, wheel.right() - 30.0)] {
            let r = egui::Rect::from_center_size(egui::pos2(side, center.y), egui::vec2(44.0, 44.0));
            let can = if dir < 0 { at > 0 } else { at + 1 < visible.len() };
            if !can {
                continue;
            }
            let resp = ui.interact(r, egui::Id::new(("wheel-arrow", dir)), egui::Sense::click());
            let p = ui.painter();
            p.circle_filled(r.center(), 22.0, if resp.hovered() { t.panel_hi } else { t.panel.gamma_multiply(0.8) });
            let c = r.center();
            let f = dir as f32;
            p.add(egui::Shape::line(vec![c + egui::vec2(-4.0 * f, -9.0), c + egui::vec2(5.0 * f, 0.0), c + egui::vec2(-4.0 * f, 9.0)], egui::Stroke::new(3.0_f32, t.text)));
            if resp.clicked() {
                self.turn_wheel(dir);
            }
        }
        ui.allocate_rect(wheel, egui::Sense::hover());
        // The chosen title: its name, then its buttons, centred.
        let i = visible[at];
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(&self.s.titles[i].name).size(28.0).strong().color(t.text));
            let engine = if self.s.titles[i].engine.is_empty() {
                "VIbe".to_owned()
            } else {
                builds::catalog().iter().find(|p| p.id == self.s.titles[i].engine).map_or_else(|| self.s.titles[i].engine.clone(), |p| p.name.to_owned())
            };
            ui.label(egui::RichText::new(format!("{}  ·  {}/{}  ·  starts with {engine}", self.s.titles[i].folder.display(), at + 1, visible.len())).color(t.weak).small());
            ui.add_space(8.0);
            let job = self.running_job(i);
            let game = jobs::GAME.load(std::sync::atomic::Ordering::Relaxed);
            let w = [170.0, 150.0];
            let total = w.iter().sum::<f32>() + 20.0 + if job.is_some() { 130.0 } else { 0.0 };
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                if let Some(n) = job {
                    if action(ui, t, Some(Icon::Stop), "Stop", egui::vec2(120.0, 48.0), t.bad).clicked() {
                        self.jobs[n].stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                } else {
                    let r = action_enabled(ui, t, Some(Icon::Play), "Launch", egui::vec2(w[0], 48.0), t.good, !game);
                    let r = if game { r.on_disabled_hover_text("A game is running (one at a time).") } else { r };
                    if r.clicked() {
                        self.launch(i);
                    }
                }
                if action(ui, t, Some(Icon::Gear), "Options", egui::vec2(w[1], 48.0), t.panel_hi).clicked() {
                    self.editing = Some(i);
                    self.title_tab = TitleTab::Graphics;
                }
            });
        });
    }

    /// Turns the wheel by `by` titles (it stops at the ends).
    pub(super) fn turn_wheel(&mut self, by: i32) {
        let visible: Vec<usize> = if self.show_hidden { (0..self.s.titles.len()).collect() } else { self.visible() };
        if visible.is_empty() {
            return;
        }
        let at = self.selected.and_then(|s| visible.iter().position(|&v| v == s)).unwrap_or(0) as i32;
        let to = (at + by).clamp(0, visible.len() as i32 - 1) as usize;
        self.selected = Some(visible[to]);
    }
}
