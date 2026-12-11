//! The frame around every page: the theme's background over the whole
//! window, the bar along the top (the VIbe mark, the five tabs with their
//! icons, the clock and the controllers), the activity dock (a graph of the
//! PC's use with the job under way, its step and time left, and the game's
//! state beneath it), and the hints along the bottom, drawn for the device
//! last used. Controllers and the keyboard move between widgets the same
//! way: directions move the focus, accept presses, back goes back.

use std::time::Duration;

use eframe::egui;

use super::*;
use crate::pad::{Device, PadEvent};
use crate::theme::Theme;

/// The menu's width down the left, and the mark's height at its top.
const RAIL_W: f32 = 236.0;
const MARK_H: f32 = 104.0;

impl App {
    pub(super) fn theme(&self) -> &'static Theme {
        &crate::theme::THEMES[self.s.theme % crate::theme::THEMES.len()]
    }

    /// The whole window.
    pub(super) fn shell(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        crate::theme::apply(ctx, t);
        let time = if self.s.still_background { 0.0 } else { ctx.input(|i| i.time) };
        let screen = ctx.screen_rect();
        let bg = ctx.layer_painter(egui::LayerId::background());
        crate::theme::paint_background(&bg, screen, self.s.theme, time);
        if !self.s.still_background {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.mark.as_ref().is_none_or(|m| (m.0 - ctx.pixels_per_point()).abs() > 0.01) {
            let ppp = ctx.pixels_per_point();
            let c = crate::art::brand(MARK_H * ppp);
            let image = egui::ColorImage::from_rgba_premultiplied([c.w, c.h], &c.premultiplied_rgba8());
            self.mark = Some((ppp, ctx.load_texture("mark", image, egui::TextureOptions::LINEAR)));
        }
        self.fit_window(ctx);
        // What of the window lies past the screen's edge (a window the system
        // made larger than the screen) is left empty, so the pages, the dock
        // and the hints stay on the screen and scroll as they should.
        let over = self.past_screen(ctx);
        if over.y >= 1.0 {
            egui::TopBottomPanel::bottom("past-screen-y").frame(egui::Frame::new()).show_separator_line(false).exact_height(over.y).show(ctx, |_| {});
        }
        if over.x >= 1.0 {
            egui::SidePanel::right("past-screen-x").frame(egui::Frame::new()).show_separator_line(false).resizable(false).exact_width(over.x).show(ctx, |_| {});
        }
        egui::SidePanel::left("rail")
            .frame(egui::Frame::new().fill(t.bg.gamma_multiply(0.6)).inner_margin(egui::Margin::symmetric(14, 18)))
            .exact_width(RAIL_W)
            .resizable(false)
            .show(ctx, |ui| self.rail(ui));
        egui::TopBottomPanel::bottom("hints")
            .frame(egui::Frame::new().fill(t.bg.gamma_multiply(0.6)).inner_margin(egui::Margin::symmetric(18, 6)))
            .exact_height(38.0)
            .show(ctx, |ui| self.hints(ui));
        let busy = self.jobs.iter().any(|j| matches!(j.status(), Status::Running | Status::Waiting));
        if (self.tab == Tab::Library && self.editing.is_none()) || busy {
            let h = if self.dock_folded {
                44.0
            } else if self.shader_note_text().is_some() {
                154.0
            } else {
                132.0
            };
            egui::TopBottomPanel::bottom("dock")
                .frame(egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 4, bottom: 8 }))
                .exact_height(h)
                .show(ctx, |ui| self.dock(ui));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 14, bottom: 8 }))
            .show(ctx, |ui| {
                if !self.message.is_empty() {
                    let msg = self.message.clone();
                    egui::Frame::new().fill(t.accent_soft.gamma_multiply(0.6)).corner_radius(10.0).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            crate::icons::paint(ui.painter(), egui::Rect::from_min_size(ui.cursor().min, egui::vec2(18.0, 18.0)), Icon::Info, t.text);
                            ui.add_space(24.0);
                            ui.label(egui::RichText::new(msg).color(t.text));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                                    self.message.clear();
                                }
                            });
                        });
                    });
                    ui.add_space(8.0);
                }
                // Updates found as the launcher started, offered until answered.
                self.update_offer(ui);
                match self.tab {
                    Tab::Library if self.editing.is_some() => self.title_page(ctx, ui),
                    Tab::Library => self.library(ctx, ui),
                    Tab::News => self.news_page(ui),
                    Tab::Builds => self.build_manager(ui),
                    Tab::Downloads => self.download_manager(ui),
                    Tab::Mods => self.mods_page(ctx, ui),
                    Tab::Tools => self.tools_page(ctx, ui),
                    Tab::Settings => self.settings_page(ui),
                }
            });
    }

    /// The menu down the left: the mark at the top, the six pages, then at
    /// the bottom the clock, the controllers and Shut Down.
    fn rail(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let full = ui.max_rect();
        if let Some((_, mark)) = &self.mark {
            let size = egui::vec2(MARK_H * mark.size()[0] as f32 / mark.size()[1] as f32, MARK_H);
            let rect = egui::Rect::from_center_size(egui::pos2(full.center().x, full.top() + MARK_H / 2.0 + 4.0), size);
            ui.painter().image(mark.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        let mut y = full.top() + MARK_H + 34.0;
        let mut picked = None;
        let item = |ui: &mut egui::Ui, y: f32, w: f32, id: &str, icon: Option<Icon>, label: &str, on: bool, fill_on: egui::Color32| -> egui::Response {
            let rect = egui::Rect::from_min_size(egui::pos2(full.left(), y), egui::vec2(w, 48.0));
            let r = ui.interact(rect, egui::Id::new(("rail", id)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label));
            let p = ui.painter();
            if on {
                p.rect_filled(rect, 14.0, fill_on);
            } else if r.hovered() || r.has_focus() {
                p.rect_filled(rect, 14.0, egui::Color32::from_white_alpha(20));
            }
            focus_ring(ui, &r, rect, t);
            let color = if on || r.hovered() { egui::Color32::WHITE } else { t.text.gamma_multiply(0.85) };
            let g = p.layout_no_wrap(label.to_owned(), egui::FontId::proportional(16.0), color);
            let side = 22.0;
            let left = rect.left() + 18.0;
            if let Some(icon) = icon {
                crate::icons::paint(p, egui::Rect::from_center_size(egui::pos2(left + side / 2.0, rect.center().y), egui::vec2(side, side)), icon, color);
            }
            p.galley(egui::pos2(left + side + 14.0, rect.center().y - g.size().y / 2.0), g, color);
            r
        };
        for tab in Tab::ALL {
            if item(ui, y, full.width(), tab.label(), Some(tab.icon()), tab.label(), self.tab == tab, t.accent).clicked() {
                picked = Some(tab);
            }
            y += 54.0;
        }
        if let Some(tab) = picked {
            self.go_to(tab);
        }
        // The bottom: the clock and the controllers, then Shut Down with the
        // fullscreen button beside it.
        let bottom = full.bottom();
        let p = ui.painter();
        p.text(egui::pos2(full.center().x, bottom - 92.0), egui::Align2::CENTER_CENTER, local_clock(), egui::FontId::proportional(20.0), t.text);
        let pads = self.pads.connected();
        let line = if pads.is_empty() { "No controller".to_owned() } else { pads.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().join(", ") };
        let at = egui::Rect::from_center_size(egui::pos2(full.left() + 12.0, bottom - 66.0), egui::vec2(18.0, 18.0));
        crate::icons::paint(p, at, Icon::Controller, if pads.is_empty() { t.weak } else { t.good });
        p.text(egui::pos2(full.left() + 28.0, bottom - 66.0), egui::Align2::LEFT_CENTER, super::buildmgr::short(&line, 24), egui::FontId::proportional(12.5), t.weak);
        const FULL_W: f32 = 48.0;
        let r = item(ui, bottom - 50.0, full.width() - FULL_W - 8.0, "shutdown", None, "", false, t.bad);
        let rect = r.rect;
        let color = if r.hovered() || r.has_focus() { egui::Color32::WHITE } else { t.text.gamma_multiply(0.85) };
        let side = 22.0;
        let g = ui.painter().layout_no_wrap("Shut Down".to_owned(), egui::FontId::proportional(16.0), color);
        let left = rect.left() + 18.0;
        power_icon(ui.painter(), egui::Rect::from_center_size(egui::pos2(left + side / 2.0, rect.center().y), egui::vec2(side, side)), color);
        ui.painter().galley(egui::pos2(left + side + 14.0, rect.center().y - g.size().y / 2.0), g, color);
        let fs_rect = egui::Rect::from_min_size(egui::pos2(full.right() - FULL_W, bottom - 50.0), egui::vec2(FULL_W, 48.0));
        let full_now = !self.s.windowed;
        let tip = if full_now { "Windowed (F11)" } else { "Fullscreen (F11)" };
        let fr = ui.interact(fs_rect, egui::Id::new(("rail", "fullscreen")), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
        fr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
        if fr.hovered() || fr.has_focus() {
            ui.painter().rect_filled(fs_rect, 14.0, egui::Color32::from_white_alpha(20));
        }
        focus_ring(ui, &fr, fs_rect, t);
        let fcolor = if fr.hovered() || fr.has_focus() { egui::Color32::WHITE } else { t.text.gamma_multiply(0.85) };
        crate::icons::paint(ui.painter(), egui::Rect::from_center_size(fs_rect.center(), egui::vec2(22.0, 22.0)), if full_now { Icon::Windowed } else { Icon::Fullscreen }, fcolor);
        if fr.clicked() {
            self.set_fullscreen(ui.ctx(), !full_now);
        }
        if r.clicked() {
            let busy = self.jobs.iter().any(Job::busy) || jobs::GAME.load(std::sync::atomic::Ordering::Relaxed);
            if busy {
                self.closing = true;
            } else {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Asked when Shut Down is pressed while a build, warm-up or game runs.
    pub(super) fn shut_down_ask(&mut self, ctx: &egui::Context) {
        if !self.closing {
            return;
        }
        let t = self.theme();
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::new("shut-down")).frame(egui::Frame::new().fill(t.panel).corner_radius(18.0).inner_margin(24.0)).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(egui::RichText::new("Shut down the launcher?").size(22.0).strong().color(t.text));
            ui.label(egui::RichText::new("Something is still running: shutting down stops it (a game started from here is closed too).").color(t.weak));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if action(ui, t, None, "Shut Down", egui::vec2(160.0, 42.0), t.bad).clicked() {
                    answer = Some(true);
                }
                let stay = action(ui, t, Some(Icon::Back), "Stay", egui::vec2(140.0, 42.0), t.panel_hi);
                if !ui.memory(|m| m.focused().is_some()) {
                    stay.request_focus();
                }
                if stay.clicked() {
                    answer = Some(false);
                }
            });
        });
        if shown.should_close() && answer.is_none() {
            answer = Some(false);
        }
        match answer {
            Some(true) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Some(false) => self.closing = false,
            None => {}
        }
    }

    pub(super) fn go_to(&mut self, tab: Tab) {
        self.tab = tab;
        self.editing = None;
    }

    /// The hints along the bottom, for the device last used.
    fn hints(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let device = self.pads.last_device();
        let mut list: Vec<(PadEvent, &str)> = vec![(PadEvent::Accept, "Select"), (PadEvent::Back, "Back")];
        list.push((PadEvent::TabPrev, ""));
        list.push((PadEvent::TabNext, "Tabs"));
        if self.tab == Tab::Library && self.editing.is_none() {
            list.push((PadEvent::Start, "Launch"));
            list.push((PadEvent::Options, "Options"));
        } else if self.editing.is_some() || self.tab == Tab::Settings || self.tab == Tab::Mods {
            list.push((PadEvent::SubPrev, ""));
            list.push((PadEvent::SubNext, "Pages"));
        }
        let rect = ui.max_rect();
        let mut x = rect.right();
        let y = rect.center().y;
        let p = ui.painter();
        for (ev, label) in list.iter().rev() {
            if !label.is_empty() {
                let g = p.layout_no_wrap((*label).to_owned(), egui::FontId::proportional(14.0), t.text);
                x -= g.size().x;
                p.galley(egui::pos2(x, y - g.size().y / 2.0), g, t.text);
                x -= 8.0;
            }
            let w = crate::pad::prompt_width(p, device, *ev, 22.0);
            crate::pad::paint_prompt(p, egui::pos2(x - w / 2.0, y), device, *ev, 22.0);
            x -= w + if label.is_empty() { 6.0 } else { 22.0 };
        }
        let what = match device {
            Device::KeyboardMouse => "Keyboard and mouse",
            Device::Xbox => "Xbox controller",
            Device::PlayStation => "PlayStation controller",
            Device::OtherPad => "Controller",
        };
        let icon = if device == Device::KeyboardMouse { Icon::Keyboard } else { Icon::Controller };
        crate::icons::paint(p, egui::Rect::from_center_size(egui::pos2(rect.left() + 11.0, y), egui::vec2(20.0, 20.0)), icon, t.weak);
        p.text(egui::pos2(rect.left() + 28.0, y), egui::Align2::LEFT_CENTER, what, egui::FontId::proportional(13.0), t.weak);
    }

    /// The activity dock: the PC's use as a graph (processor, card, memory),
    /// the build or warm-up under way with its bar and time left, and the
    /// game's state on one line beneath.
    fn dock(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(rect, 14.0, t.panel.gamma_multiply(0.92));
        p.rect_stroke(rect, 14.0, egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(16)), egui::StrokeKind::Inside);
        let inner = rect.shrink2(egui::vec2(14.0, 8.0));
        // The newest build or warm-up step, a running one first; and the game.
        let snaps: Vec<_> = self.jobs.iter().map(|j| (j.status(), j.snapshot())).collect();
        let mut work: Option<(usize, jobs::Step, String)> = None;
        let mut game: Option<(usize, jobs::Step)> = None;
        for (n, (_, (title, steps, _, _))) in snaps.iter().enumerate().rev() {
            for st in steps {
                match st.kind {
                    Kind::Game => {
                        if game.as_ref().is_none_or(|(_, g)| g.status != Status::Running && st.status == Status::Running) {
                            game.get_or_insert((n, st.clone()));
                        }
                    }
                    _ => {
                        let better = match &work {
                            None => true,
                            Some((_, w, _)) => w.status != Status::Running && st.status == Status::Running,
                        };
                        if better {
                            work = Some((n, st.clone(), title.clone()));
                        }
                    }
                }
            }
        }
        // The fold button.
        let fold = egui::Rect::from_min_size(egui::pos2(inner.right() - 24.0, inner.top()), egui::vec2(24.0, 22.0));
        let fr = ui.interact(fold, egui::Id::new("dock-fold"), egui::Sense::click()).on_hover_text(if self.dock_folded { "Show the graph" } else { "Fold to one line" });
        {
            let c = fold.center();
            let d = if self.dock_folded { -1.0 } else { 1.0 };
            let col = if fr.hovered() { t.text } else { t.weak };
            p.add(egui::Shape::line(vec![c + egui::vec2(-6.0, -3.0 * d), c + egui::vec2(0.0, 3.0 * d), c + egui::vec2(6.0, -3.0 * d)], egui::Stroke::new(2.0_f32, col)));
        }
        if fr.clicked() {
            self.dock_folded = !self.dock_folded;
        }
        let history = self.monitor.history();
        let last = history.last().copied().unwrap_or_default();
        if self.dock_folded {
            let line = match &work {
                Some((_, st, title)) if st.status == Status::Running => format!(
                    "{title}: {}  {}{}",
                    st.name,
                    st.progress.fraction.map_or("working".into(), |f| format!("{:.0}%", f * 100.0)),
                    st.progress.eta.map_or(String::new(), |e| format!(", about {} left", clock(e)))
                ),
                _ => "Nothing running".into(),
            };
            p.text(egui::pos2(inner.left(), inner.center().y), egui::Align2::LEFT_CENTER, line, egui::FontId::proportional(14.0), t.text);
            let usage = format!("CPU {:.0}%   Memory {:.0}%{}", last.cpu * 100.0, last.mem * 100.0, last.gpu.map_or(String::new(), |g| format!("   GPU {:.0}%", g * 100.0)));
            let used = p.text(egui::pos2(inner.right() - 34.0, inner.center().y), egui::Align2::RIGHT_CENTER, usage, egui::FontId::proportional(13.0), t.weak);
            // Folded, the shader note is an icon; its words show on hover.
            if let Some((note, why)) = self.shader_note_text() {
                let at = egui::Rect::from_center_size(egui::pos2(used.left() - 18.0, inner.center().y), egui::vec2(16.0, 16.0));
                crate::icons::paint(&p, at, Icon::Info, t.weak);
                ui.interact(at.expand(4.0), egui::Id::new("dock-shader-note"), egui::Sense::hover()).on_hover_text(format!("{note}\n\nWhy: {why}."));
            }
            return;
        }
        // Left: the graph.
        let graph = egui::Rect::from_min_size(inner.min, egui::vec2((inner.width() * 0.42).min(520.0), inner.height()));
        paint_graph(&p, graph, &history, t);
        // Right: the job, its bar, time left; the game beneath.
        let info = egui::Rect::from_min_max(egui::pos2(graph.right() + 20.0, inner.top()), egui::pos2(inner.right() - 30.0, inner.bottom()));
        let mut y = info.top() + 2.0;
        match &work {
            Some((n, st, title)) => {
                let state = match st.status {
                    Status::Running => "Working",
                    Status::Waiting => "Waiting",
                    Status::Done => "Done",
                    Status::Failed => "Failed",
                    Status::Stopped => "Stopped",
                };
                p.text(egui::pos2(info.left(), y), egui::Align2::LEFT_TOP, format!("{state}: {title}"), egui::FontId::proportional(15.0), t.text);
                y += 20.0;
                p.text(egui::pos2(info.left(), y), egui::Align2::LEFT_TOP, &st.name, egui::FontId::proportional(13.0), t.weak);
                y += 20.0;
                let bar = egui::Rect::from_min_size(egui::pos2(info.left(), y), egui::vec2(info.width(), 10.0));
                p.rect_filled(bar, 5.0, egui::Color32::from_white_alpha(22));
                let f = match st.status {
                    Status::Done => 1.0,
                    _ => st.progress.fraction.unwrap_or(0.0),
                };
                let mut fill = bar;
                fill.set_width(bar.width() * f.clamp(0.0, 1.0));
                let color = if st.status == Status::Failed { t.bad } else { t.accent };
                p.rect_filled(fill, 5.0, color);
                if st.status == Status::Running && st.progress.fraction.is_none() {
                    // An unknown share: a light that runs along the bar.
                    let tm = ui.input(|i| i.time) as f32;
                    let x = bar.left() + (tm * 0.6).fract() * bar.width();
                    p.rect_filled(egui::Rect::from_center_size(egui::pos2(x, bar.center().y), egui::vec2(60.0, 10.0)), 5.0, color.gamma_multiply(0.8));
                }
                y += 16.0;
                let mut under = Vec::new();
                if let Some(f) = st.progress.fraction {
                    under.push(format!("{:.0}%", f * 100.0));
                }
                if let Some(e) = st.progress.eta {
                    under.push(format!("about {} left", clock(e)));
                }
                if let Some(s) = st.started
                    && st.status == Status::Running
                {
                    under.push(format!("{} so far", clock(s.elapsed())));
                }
                if !st.progress.detail.is_empty() {
                    under.push(st.progress.detail.chars().take(80).collect());
                }
                p.text(egui::pos2(info.left(), y), egui::Align2::LEFT_TOP, under.join("  ·  "), egui::FontId::proportional(12.5), t.weak);
                // Stop and Output, small, at the right.
                let n = *n;
                let running = matches!(snaps[n].0, Status::Running | Status::Waiting);
                let b = egui::Rect::from_min_size(egui::pos2(info.right() - 150.0, info.top()), egui::vec2(70.0, 24.0));
                if running && ui.put(b, egui::Button::new("Stop").small()).clicked() {
                    self.jobs[n].stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                let b2 = egui::Rect::from_min_size(egui::pos2(info.right() - 74.0, info.top()), egui::vec2(70.0, 24.0));
                if ui.put(b2, egui::Button::new("Output").small()).clicked() {
                    self.output = Some(n);
                }
            }
            None => {
                p.text(egui::pos2(info.left(), y), egui::Align2::LEFT_TOP, "No builds or warm-ups running", egui::FontId::proportional(15.0), t.weak);
            }
        }
        // The game, one line.
        let gy = info.bottom() - 12.0;
        // Above it, quietly, the note about shaders being made anew.
        if let Some((note, why)) = self.shader_note_text() {
            let g = p.layout(note, egui::FontId::proportional(12.5), t.weak, (info.width() - 100.0).max(200.0));
            // Its last line ends just above the game's line.
            let text_rect = egui::Rect::from_min_size(egui::pos2(info.left() + 20.0, gy - 12.0 - g.size().y), g.size());
            let at = egui::Rect::from_center_size(egui::pos2(info.left() + 7.0, text_rect.top() + 8.0), egui::vec2(14.0, 14.0));
            crate::icons::paint(&p, at, Icon::Info, t.weak);
            p.galley(text_rect.min, g, t.weak);
            ui.interact(text_rect.union(at), egui::Id::new("dock-shader-note"), egui::Sense::hover()).on_hover_text(format!("Why: {why}."));
        }
        let (word, color, detail) = match &game {
            Some((_, g)) => match g.status {
                Status::Running => ("Game running", t.good, g.progress.detail.clone()),
                Status::Waiting => ("Game starting", t.weak, g.progress.detail.clone()),
                Status::Failed => (
                    "Game crashed",
                    t.bad,
                    g.exit_code.map_or(g.progress.detail.clone(), |c| format!("{:#010X}{}", c as u32, crash_name(c as u32))),
                ),
                Status::Stopped => ("Game stopped", t.weak, String::new()),
                Status::Done => ("Game closed", t.weak, String::new()),
            },
            None => ("No game running", t.weak, String::new()),
        };
        p.circle_filled(egui::pos2(info.left() + 5.0, gy), 5.0, color);
        p.text(egui::pos2(info.left() + 16.0, gy), egui::Align2::LEFT_CENTER, format!("{word}{}", if detail.is_empty() { String::new() } else { format!("  ·  {detail}") }), egui::FontId::proportional(13.0), t.text);
        if let Some((n, g)) = &game
            && let Some(log) = &g.log
        {
            let b = egui::Rect::from_min_size(egui::pos2(info.right() - 74.0, gy - 11.0), egui::vec2(70.0, 22.0));
            if ui.put(b, egui::Button::new("Log").small()).on_hover_text(log.display().to_string()).clicked() {
                open(log);
            }
            let _ = n;
        }
        // Old finished jobs are let go so the list stays short.
        while self.jobs.len() > 12 {
            match self.jobs.iter().position(|j| matches!(j.status(), Status::Done | Status::Failed | Status::Stopped)) {
                Some(n) => {
                    self.jobs.remove(n);
                    self.output = None;
                }
                None => break,
            }
        }
    }

    /// Turns controller presses into the launcher's moves: directions and
    /// accept as the keyboard's arrows and Enter (so focus moves the same
    /// way for both), the rest as the launcher's own actions.
    pub(super) fn pad_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // F11 goes in and out of fullscreen, as in a browser, from anywhere.
        if raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::F11, pressed: true, repeat: false, .. })) {
            self.set_fullscreen(ctx, self.s.windowed);
        }
        // A key or the mouse: the hints show the keyboard's.
        let typed = raw.events.iter().any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::PointerButton { .. } | egui::Event::Text(_)));
        if typed {
            self.pads.saw_keyboard_mouse();
        }
        let typing = ctx.wants_keyboard_input();
        // The keyboard's own shortcuts for the same moves, outside text boxes.
        if !typing {
            for e in &raw.events.clone() {
                if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = e
                    && !modifiers.ctrl
                    && !modifiers.alt
                {
                    match key {
                        egui::Key::Escape => self.pad_action(PadEvent::Back),
                        egui::Key::Q => self.pad_action(PadEvent::TabPrev),
                        egui::Key::E => self.pad_action(PadEvent::TabNext),
                        egui::Key::Num1 => self.pad_action(PadEvent::SubPrev),
                        egui::Key::Num3 => self.pad_action(PadEvent::SubNext),
                        egui::Key::F => self.pad_action(PadEvent::Options),
                        egui::Key::Space if ctx.memory(|m| m.focused().is_none()) => self.pad_action(PadEvent::Start),
                        _ => {}
                    }
                }
            }
        }
        let events = self.pads.poll();
        if events.is_empty() {
            if self.pads.wants_more() {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
            return;
        }
        let nothing_focused = ctx.memory(|m| m.focused().is_none());
        let key = |raw: &mut egui::RawInput, k: egui::Key| {
            for pressed in [true, false] {
                raw.events.push(egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
            }
        };
        for ev in events {
            match ev {
                PadEvent::Up | PadEvent::Down | PadEvent::Left | PadEvent::Right => {
                    // On the wheel with nothing focused, left and right turn it.
                    if self.tab == Tab::Library && self.editing.is_none() && nothing_focused && matches!(ev, PadEvent::Left | PadEvent::Right) {
                        self.turn_wheel(if ev == PadEvent::Left { -1 } else { 1 });
                    } else if nothing_focused {
                        // The first move lands on the first control.
                        key(raw, egui::Key::Tab);
                    } else {
                        key(
                            raw,
                            match ev {
                                PadEvent::Up => egui::Key::ArrowUp,
                                PadEvent::Down => egui::Key::ArrowDown,
                                PadEvent::Left => egui::Key::ArrowLeft,
                                _ => egui::Key::ArrowRight,
                            },
                        );
                    }
                }
                PadEvent::Accept => {
                    if nothing_focused && self.tab == Tab::Library && self.editing.is_none() {
                        self.pad_action(PadEvent::Start);
                    } else {
                        key(raw, egui::Key::Enter);
                    }
                }
                other => self.pad_action(other),
            }
        }
        ctx.request_repaint();
    }

    /// The launcher's own moves, from a controller or their keys.
    fn pad_action(&mut self, ev: PadEvent) {
        let step = |all: &[Tab], at: Tab, by: i32| {
            let n = all.iter().position(|t| *t == at).unwrap_or(0) as i32;
            all[((n + by).rem_euclid(all.len() as i32)) as usize]
        };
        match ev {
            PadEvent::Back => {
                if self.output.is_some() {
                    self.output = None;
                } else if self.outside.pending.is_some() {
                    self.outside.pending = None;
                } else if self.editing.is_some() {
                    self.editing = None;
                } else if self.outside.selected.is_some() && self.tab == Tab::Builds {
                    self.outside.selected = None;
                } else if self.tab != Tab::Library {
                    self.go_to(Tab::Library);
                }
            }
            PadEvent::TabPrev => self.go_to(step(&Tab::ALL, self.tab, -1)),
            PadEvent::TabNext => self.go_to(step(&Tab::ALL, self.tab, 1)),
            PadEvent::SubPrev | PadEvent::SubNext => {
                let by = if ev == PadEvent::SubPrev { -1 } else { 1 };
                let cycle = |n: usize, len: usize| ((n as i32 + by).rem_euclid(len as i32)) as usize;
                if self.editing.is_some() {
                    let n = TitleTab::ALL.iter().position(|x| *x == self.title_tab).unwrap_or(0);
                    self.title_tab = TitleTab::ALL[cycle(n, TitleTab::ALL.len())];
                } else if self.tab == Tab::Settings {
                    let n = SettingsTab::ALL.iter().position(|x| *x == self.settings_tab).unwrap_or(0);
                    self.settings_tab = SettingsTab::ALL[cycle(n, SettingsTab::ALL.len())];
                } else if self.tab == Tab::Mods {
                    self.mods.getting = !self.mods.getting;
                }
            }
            PadEvent::Start => {
                if self.tab == Tab::Library
                    && let Some(i) = self.selected
                    && !jobs::GAME.load(std::sync::atomic::Ordering::Relaxed)
                    && self.running_job(i).is_none()
                {
                    self.launch(i);
                }
            }
            PadEvent::Options => {
                if self.tab == Tab::Library
                    && self.editing.is_none()
                    && let Some(i) = self.selected
                {
                    self.editing = Some(i);
                    self.title_tab = TitleTab::Graphics;
                }
            }
            _ => {}
        }
    }
}

impl App {
    /// Goes fullscreen (borderless, the whole screen it is on) or back to a
    /// window, and keeps the choice.
    pub(super) fn set_fullscreen(&mut self, ctx: &egui::Context, full: bool) {
        self.s.windowed = !full;
        self.dirty = true;
        let (monitor, outer) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect));
        if full {
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
            if let Some(m) = monitor {
                // A window of the screen's own shape, four fifths of it, in its middle
                // (a fullscreen window's corner is the screen's).
                let size = window_size(m);
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                if let Some(o) = outer.filter(|_| self.window.was_full) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(o.min + (m - size) / 2.0));
                }
            }
        }
        self.window.asked = Some(Instant::now());
        self.window.fixes = 0;
    }

    /// Fits the window to the screen it is on, from the screen's own size (in
    /// the launcher's points, so the display's scaling is in it): the
    /// smallest window allowed is never larger than the screen, and a
    /// fullscreen window that came out larger than the screen is put
    /// fullscreen again, at most three times.
    fn fit_window(&mut self, ctx: &egui::Context) {
        let (monitor, inner, fullscreen) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect, i.viewport().fullscreen));
        let Some(m) = monitor.filter(|m| m.x >= 200.0 && m.y >= 200.0) else { return };
        if fullscreen == Some(true) {
            self.window.was_full = true;
        } else if fullscreen == Some(false) {
            self.window.was_full = false;
        }
        if self.window.monitor != Some(m) {
            self.window.monitor = Some(m);
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min_window(m)));
            if self.s.windowed
                && let Some(r) = inner
                && (r.width() > m.x || r.height() > m.y)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(window_size(m)));
            }
        }
        let settled = self.window.asked.is_none_or(|a| a.elapsed() > Duration::from_millis(900));
        if !self.s.windowed
            && settled
            && self.window.fixes < 3
            && let Some(r) = inner
            && (r.width() > m.x + 2.0 || r.height() > m.y + 2.0)
        {
            self.window.fixes += 1;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min_window(m)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(m));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            self.window.asked = Some(Instant::now());
        }
        if !settled {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }

    /// How far the fullscreen window reaches past the screen, if it does.
    fn past_screen(&self, ctx: &egui::Context) -> egui::Vec2 {
        if self.s.windowed {
            return egui::Vec2::ZERO;
        }
        let (monitor, fullscreen) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().fullscreen));
        let (Some(m), Some(true)) = (monitor, fullscreen) else { return egui::Vec2::ZERO };
        let screen = ctx.screen_rect().size();
        // Never more than a third of the window, whatever was measured.
        egui::vec2((screen.x - m.x).clamp(0.0, screen.x / 3.0), (screen.y - m.y).clamp(0.0, screen.y / 3.0))
    }
}

/// The launcher's window and the screen it is on.
#[derive(Default)]
pub(super) struct WindowFit {
    /// The screen's size when last fitted to, in points.
    monitor: Option<egui::Vec2>,
    /// When the last change of mode was asked for.
    asked: Option<Instant>,
    /// Fullscreen asked for again because the window was larger than the screen.
    fixes: u8,
    /// The window was last seen fullscreen.
    was_full: bool,
}

/// The smallest window: 1024 by 640, or four fifths of a smaller screen.
fn min_window(m: egui::Vec2) -> egui::Vec2 {
    egui::vec2(1024.0, 640.0).min(m * 0.8)
}

/// A window of the screen's shape: four fifths of it, no smaller than the smallest.
fn window_size(m: egui::Vec2) -> egui::Vec2 {
    (m * 0.8).max(min_window(m)).min(m)
}

/// The PC's use over the last two minutes, as Steam draws a download: filled
/// lines for the processor and the card, a thin one for memory, a grid, and
/// the newest figures in the corner.
fn paint_graph(p: &egui::Painter, rect: egui::Rect, history: &[crate::sysmon::Sample], t: &Theme) {
    p.rect_filled(rect, 10.0, t.bg.gamma_multiply(0.6));
    for k in 1..4 {
        let y = rect.top() + rect.height() * k as f32 / 4.0;
        p.line_segment([egui::pos2(rect.left() + 6.0, y), egui::pos2(rect.right() - 6.0, y)], egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(10)));
    }
    let n = crate::sysmon::KEPT;
    let at = |k: usize, v: f32| {
        let x = rect.right() - 6.0 - (rect.width() - 12.0) * (history.len() - 1 - k) as f32 / (n - 1) as f32;
        egui::pos2(x, rect.bottom() - 4.0 - (rect.height() - 8.0) * v.clamp(0.0, 1.0))
    };
    let area = |vals: Vec<Option<f32>>, color: egui::Color32| {
        let pts: Vec<(usize, f32)> = vals.iter().enumerate().filter_map(|(k, v)| v.map(|v| (k, v))).collect();
        if pts.len() < 2 {
            return;
        }
        let mut mesh = egui::Mesh::default();
        for (k, v) in &pts {
            let top = at(*k, *v);
            mesh.colored_vertex(top, color.gamma_multiply(0.45));
            mesh.colored_vertex(egui::pos2(top.x, rect.bottom() - 4.0), color.gamma_multiply(0.02));
        }
        for i in 0..pts.len() as u32 - 1 {
            let b = i * 2;
            mesh.add_triangle(b, b + 1, b + 2);
            mesh.add_triangle(b + 1, b + 3, b + 2);
        }
        p.add(egui::Shape::mesh(mesh));
        let line: Vec<egui::Pos2> = pts.iter().map(|(k, v)| at(*k, *v)).collect();
        p.add(egui::Shape::line(line, egui::Stroke::new(2.0_f32, color)));
    };
    if !history.is_empty() {
        area(history.iter().map(|s| s.gpu).collect(), egui::Color32::from_rgb(90, 200, 120));
        area(history.iter().map(|s| Some(s.cpu)).collect(), t.accent);
        let mem: Vec<egui::Pos2> = history.iter().enumerate().map(|(k, s)| at(k, s.mem)).collect();
        if mem.len() > 1 {
            p.add(egui::Shape::dashed_line(&mem, egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(120, 170, 255)), 4.0, 3.0));
        }
    }
    let last = history.last().copied().unwrap_or_default();
    let mut x = rect.left() + 10.0;
    let y = rect.top() + 12.0;
    let mut legend = |name: String, color: egui::Color32| {
        p.circle_filled(egui::pos2(x + 4.0, y), 4.0, color);
        let g = p.layout_no_wrap(name, egui::FontId::proportional(12.0), t.text);
        let w = g.size().x;
        p.galley(egui::pos2(x + 12.0, y - g.size().y / 2.0), g, t.text);
        x += w + 26.0;
    };
    legend(format!("CPU {:.0}%", last.cpu * 100.0), t.accent);
    if let Some(g) = last.gpu {
        legend(format!("GPU {:.0}%", g * 100.0), egui::Color32::from_rgb(90, 200, 120));
    }
    legend(format!("Memory {:.0}%", last.mem * 100.0), egui::Color32::from_rgb(120, 170, 255));
}

/// A power symbol: a ring open at the top, and a line through the gap.
fn power_icon(p: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.4;
    let stroke = egui::Stroke::new(rect.width() / 11.0, color);
    let pts: Vec<egui::Pos2> = (0..=40)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + 0.65 + (std::f32::consts::TAU - 1.3) * k as f32 / 40.0;
            c + egui::vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(pts, stroke));
    p.line_segment([c - egui::vec2(0.0, r * 1.15), c - egui::vec2(0.0, r * 0.15)], stroke);
}

/// The time of day, for the bar (the PC's local time).
pub(super) fn local_clock() -> String {
    let stamp = jobs::stamp();
    // `YYYYMMDD-HHMMSS`.
    match (stamp.get(9..11).and_then(|h| h.parse::<u32>().ok()), stamp.get(11..13)) {
        (Some(h), Some(m)) => {
            let (h12, half) = if h == 0 {
                (12, "AM")
            } else if h < 12 {
                (h, "AM")
            } else if h == 12 {
                (12, "PM")
            } else {
                (h - 12, "PM")
            };
            format!("{h12}:{m} {half}")
        }
        _ => String::new(),
    }
}
