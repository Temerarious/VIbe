//! A title's options, laid out as a game's options menu: the build it starts
//! with first (VIbe, or a build added in the Build Manager), then tabs for
//! Graphics, Build Options, Keybinds and Details. VIbe's options are its run
//! options; an outside build's are read from its own files
//! (`crate::buildopts`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::channel;

use eframe::egui;

use super::*;
use crate::buildopts;
use crate::theme::Theme;

impl App {
    pub(super) fn title_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let Some(i) = self.editing.filter(|&i| i < self.s.titles.len()) else {
            self.editing = None;
            return;
        };
        let t = self.theme();
        self.poll_help(ctx);
        // The head: back, the cover, the name, and Launch.
        let mut back = false;
        ui.horizontal(|ui| {
            back = action(ui, t, Some(Icon::Back), "Library", egui::vec2(130.0, 40.0), t.panel_hi).clicked();
            ui.add_space(12.0);
            self.cover_tile(ctx, ui, i, egui::vec2(42.0, 56.0), 8.0);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&self.s.titles[i].name).size(26.0).strong().color(t.text));
                ui.label(egui::RichText::new("Options").color(t.weak));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = jobs::GAME.load(std::sync::atomic::Ordering::Relaxed) || self.running_job(i).is_some();
                if action_enabled(ui, t, Some(Icon::Play), "Launch", egui::vec2(150.0, 44.0), t.good, !busy).clicked() {
                    self.launch(i);
                }
            });
        });
        ui.add_space(10.0);
        // The build first: what it starts with decides the options beneath.
        self.build_picker(ui, i);
        ui.add_space(10.0);
        let tabs: Vec<(TitleTab, &str)> = TitleTab::ALL.iter().map(|tt| (*tt, tt.label())).collect();
        if let Some(tt) = tab_strip(ui, t, &tabs, self.title_tab, 170.0) {
            self.title_tab = tt;
        }
        ui.add_space(8.0);
        let engine = self.s.titles[i].engine.clone();
        egui::ScrollArea::vertical().id_salt(("title-options", i)).show(ui, |ui| {
            sheet(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match (self.title_tab, engine.is_empty()) {
                    (TitleTab::Graphics, true) => self.vibe_graphics(ui, i),
                    (TitleTab::Test, true) => self.vibe_test(ui, i),
                    (TitleTab::Graphics, false) => self.outside_options(ui, i, &engine, true),
                    (TitleTab::Test, false) => self.outside_options(ui, i, &engine, false),
                    (TitleTab::Keybinds, _) => self.keybinds(ui, i),
                    (TitleTab::Mods, _) => self.title_mods(ctx, ui, i),
                    (TitleTab::Details, _) => self.details(ctx, ui, i),
                }
            });
        });
        if back {
            self.editing = None;
        }
    }

    /// The builds a title can start with: VIbe, then every build added in
    /// the Build Manager, as large buttons, the chosen one lit.
    fn build_picker(&mut self, ui: &mut egui::Ui, i: usize) {
        let t = self.theme();
        let mut all: Vec<(String, String)> = vec![(String::new(), "VIbe".into())];
        for p in builds::catalog() {
            if self.s.builds.get(p.id).is_some_and(|c| c.added) {
                all.push((p.id.to_owned(), p.name.to_owned()));
            }
        }
        let current = self.s.titles[i].engine.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Build").size(17.0).strong().color(t.text));
            ui.add_space(8.0);
            for (id, name) in &all {
                let on = *id == current;
                let fill = if on { t.accent } else { t.panel_hi };
                let icon = if id.is_empty() { Some(Icon::Star) } else { Some(Icon::Build) };
                if action(ui, t, icon, name, egui::vec2(150.0, 38.0), fill).clicked() && !on {
                    self.s.titles[i].engine = id.clone();
                    self.changed();
                }
            }
            if all.len() == 1 {
                ui.label(egui::RichText::new("Add other builds in the Build Manager to choose them here.").color(t.weak));
            }
        });
        if current.is_empty() {
            ui.add_space(6.0);
            let mut own = self.s.titles[i].run.is_some();
            if toggle(ui, &mut own, "This title keeps its own options (off: it uses the shared options every other title uses)").changed() {
                self.s.titles[i].run = own.then(|| self.s.launch.clone());
                self.changed();
            }
        }
    }

    /// The run options this title uses: its own, or the shared ones.
    fn options_mut(&mut self, i: usize) -> &mut LaunchOptions {
        if self.s.titles[i].run.is_some() {
            self.s.titles[i].run.as_mut().unwrap_or(&mut self.s.launch)
        } else {
            &mut self.s.launch
        }
    }

    fn vibe_graphics(&mut self, ui: &mut egui::Ui, i: usize) {
        let t = self.theme();
        let shared = self.s.titles[i].run.is_none();
        heading(ui, t, "Graphics", if shared { "Shared by every title without its own options." } else { "This title's own." });
        let o = self.options_mut(i);
        let changed = graphics_rows(ui, t, o);
        ui.add_space(10.0);
        egui::CollapsingHeader::new(egui::RichText::new("Options that are not built yet").color(t.weak)).id_salt("gfx-later").show(ui, |ui| {
            for (name, kind, why) in LATER {
                option_row(ui, t, name, why, |ui| {
                    ui.label(egui::RichText::new(*kind).color(t.weak));
                    false
                });
            }
        });
        if changed {
            self.changed();
        }
    }

    fn vibe_test(&mut self, ui: &mut egui::Ui, i: usize) {
        let t = self.theme();
        let root = self.s.root();
        let mut download = false;
        heading(ui, t, "Build and run", "Which VIbe build runs, how it starts, and what it records.");
        let mut heap = std::mem::take(&mut self.heap);
        let o = self.options_mut(i);
        let mut changed = run_rows(ui, t, o, root.as_deref(), &mut download, &mut heap);
        ui.add_space(12.0);
        heading(ui, t, "Test switches", "Groups go on top of the starting switches. Several can be on at once.");
        let o = self.options_mut(i);
        changed |= test_rows(ui, t, o, root.as_deref());
        self.heap = heap;
        if changed {
            self.changed();
        }
        if download {
            self.download_nvidia();
        }
        if let Some(root) = root {
            ui.add_space(8.0);
            egui::CollapsingHeader::new(egui::RichText::new("Every switch this title's next run gets").color(t.weak)).id_salt("all-switches").show(ui, |ui| {
                let (env, _) = self.run_env(i, &root, "STAMP", false);
                for (n, v) in &env {
                    ui.label(egui::RichText::new(format!("{n}={v}")).monospace().small());
                }
            });
        }
    }

    /// An outside build's options for this title, as its files give them:
    /// the Graphics ones or the rest.
    fn outside_options(&mut self, ui: &mut egui::Ui, i: usize, id: &str, graphics: bool) {
        let t = self.theme();
        let Some(project) = builds::catalog().iter().find(|p| p.id == id) else {
            ui.label("This build is no longer known to the launcher.");
            return;
        };
        let source = self.s.data_root.as_ref().map(|r| builds::folder(r, id).join("source"));
        let help = self.s.builds.get(id).map(|c| c.help.clone()).unwrap_or_default();
        if !self.build_switches.contains_key(id)
            && let Some(src) = source.as_ref().filter(|s| s.is_dir())
        {
            self.build_switches.insert(id.to_owned(), buildopts::env_switches(src));
        }
        let switches = self.build_switches.get(id).cloned().unwrap_or_default();
        let opts = buildopts::options(&help, &switches);
        heading(
            ui,
            t,
            if graphics { "Graphics" } else { "Build Options" },
            &format!("{}'s own options, read from its files: its program's play --help and the switches its source reads.", project.name),
        );
        let reading = self.help_reads.iter().any(|(b, _)| b == id);
        ui.horizontal(|ui| {
            let label = if help.is_empty() { "Read its options" } else { "Read them again" };
            if action_enabled(ui, t, Some(Icon::Refresh), label, egui::vec2(190.0, 34.0), t.panel_hi, !reading).clicked() {
                self.read_help(ui.ctx(), project);
            }
            if reading {
                ui.spinner();
            }
        });
        if opts.is_empty() {
            ui.label(egui::RichText::new(
                "Nothing read yet. Its program has to be built first (Build Manager), then its options can be read.",
            ).color(t.weak));
        }
        let values = self.s.titles[i].engine_opts.entry(id.to_owned()).or_default();
        let mut changed = false;
        for o in opts.iter().filter(|o| o.graphics == graphics) {
            let name = if o.env { o.key.clone() } else { o.key.trim_start_matches("--").replace('-', " ") };
            let about = if o.env { format!("A switch its source reads ({}).", o.key) } else { o.about.clone() };
            changed |= option_row(ui, t, &name, &about, |ui| opt_control(ui, t, o, values));
        }
        if !graphics {
            ui.add_space(8.0);
            let (args, env) = buildopts::args(&opts, values);
            ui.label(egui::RichText::new(format!("Started with: {}", args.join(" "))).monospace().small().color(t.weak));
            for (n, v) in env {
                ui.label(egui::RichText::new(format!("{n}={v}")).monospace().small().color(t.weak));
            }
        }
        if changed {
            self.changed();
        }
    }

    /// Runs an outside build's program with `play --help` on a thread of its
    /// own; its answer is kept as the build's options.
    pub(super) fn read_help(&mut self, ctx: &egui::Context, project: &builds::Project) {
        let Some(root) = self.s.data_root.clone() else {
            self.message = "Make Vibe-Data first (Settings, Paths).".into();
            return;
        };
        let source = builds::folder(&root, project.id).join("source");
        let run = self.s.builds.get(project.id).map(|c| c.run.clone()).filter(|r| !r.is_empty()).unwrap_or_else(|| project.run.to_owned());
        let Some(program) = buildopts::program(&source, &run, project.build) else {
            self.message = format!("{}'s program was not found: build it first (Build Manager).", project.name);
            return;
        };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut c = std::process::Command::new(&program);
            c.args(["play", "--help"]).current_dir(&source);
            hide_window(&mut c);
            let text = c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            let _ = tx.send(text);
            ctx.request_repaint();
        });
        self.help_reads.push((project.id.to_owned(), rx));
        self.build_switches.remove(project.id);
    }

    fn poll_help(&mut self, ctx: &egui::Context) {
        let mut done = Vec::new();
        for (n, (id, rx)) in self.help_reads.iter().enumerate() {
            match rx.try_recv() {
                Ok(text) => {
                    self.s.builds.entry(id.clone()).or_default().help = text;
                    self.dirty = true;
                    done.push(n);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
                Err(_) => done.push(n),
            }
        }
        for n in done.into_iter().rev() {
            self.help_reads.remove(n);
        }
    }

    /// Keybinds: the layout this title reads input through, and its editor
    /// beneath: each controller input with its key, or button, and combos.
    fn keybinds(&mut self, ui: &mut egui::Ui, i: usize) {
        let t = self.theme();
        heading(
            ui,
            t,
            "Keybinds",
            "How your keyboard and mouse, or your controller, reach the title. Layouts are kept in %APPDATA%\\VIbe\\input.",
        );
        // Which layout this title uses.
        let names = self.profile_choices();
        let mut choices: Vec<(usize, String)> = vec![(0, "None (the controller as it is)".into())];
        choices.extend(names.iter().enumerate().map(|(n, (_, label))| (n + 1, label.clone())));
        let current = {
            let o = self.options_mut(i);
            names.iter().position(|(n, _)| *n == o.input_profile).map_or(0, |p| p + 1)
        };
        let mut picked = current;
        let labels: Vec<(usize, &str)> = choices.iter().map(|(k, l)| (*k, l.as_str())).collect();
        option_row(ui, t, "Layout this title uses", "", |ui| stepper(ui, t, "layout", &mut picked, &labels));
        if picked != current {
            let name = if picked == 0 { String::new() } else { names[picked - 1].0.clone() };
            self.options_mut(i).input_profile = name.clone();
            // The editor shows the one chosen.
            let defaults = Profile::defaults();
            if let Some(k) = defaults.iter().position(|d| d.name == name) {
                self.default_at = Some(k);
            } else if let Some(n) = self.profiles.iter().position(|p| p.name == name) {
                self.default_at = None;
                self.profile_at = Some(n);
                self.profile_was = name;
            }
            self.changed();
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if action(ui, t, Some(Icon::Keyboard), "New keyboard layout", egui::vec2(220.0, 38.0), t.panel_hi).clicked() {
                self.default_at = None;
                let name = unique_name(&self.profiles, "Keyboard and mouse");
                self.profiles.push(Profile::keyboard_mouse(&name));
                self.profile_at = Some(self.profiles.len() - 1);
                self.profile_was = name;
                self.profile_note.clear();
            }
            if action(ui, t, Some(Icon::Controller), "New controller layout", egui::vec2(220.0, 38.0), t.panel_hi).clicked() {
                self.default_at = None;
                let name = unique_name(&self.profiles, "Controller");
                self.profiles.push(Profile::controller(&name));
                self.profile_at = Some(self.profiles.len() - 1);
                self.profile_was = name;
                self.profile_note.clear();
            }
        });
        ui.add_space(8.0);
        // The layouts to edit, as chips.
        ui.horizontal_wrapped(|ui| {
            for (k, d) in Profile::defaults().iter().enumerate() {
                if ui.selectable_label(self.default_at == Some(k), format!("🔒 {}", d.name)).clicked() {
                    self.default_at = Some(k);
                }
            }
            for n in 0..self.profiles.len() {
                let on = self.default_at.is_none() && self.profile_at == Some(n);
                if ui.selectable_label(on, &self.profiles[n].name).clicked() {
                    self.profile_at = Some(n);
                    self.default_at = None;
                    self.profile_was = self.profiles[n].name.clone();
                    self.profile_note.clear();
                }
            }
        });
        ui.separator();
        let device = self.pads.last_device();
        let pad_device = match device {
            crate::pad::Device::PlayStation => crate::pad::Device::PlayStation,
            _ => self.pads.connected().first().map_or(crate::pad::Device::Xbox, |(_, d)| *d),
        };
        if let Some(k) = self.default_at {
            let mut d = Profile::defaults_with(self.s.mouse_sensitivity)[k.min(1)].clone();
            ui.label(egui::RichText::new("A built-in layout: its keys are locked. Duplicate it to change them.").color(t.weak));
            if d.kind == profiles::Kind::KeyboardMouse {
                let mut s = d.mouse_sensitivity;
                if option_row(ui, t, "Mouse sensitivity", "", |ui| ui.add(egui::Slider::new(&mut s, 0.1..=5.0).step_by(0.05)).changed()) {
                    self.s.mouse_sensitivity = s;
                    self.dirty = true;
                }
            }
            if action(ui, t, Some(Icon::Plus), "Duplicate to change it", egui::vec2(230.0, 36.0), t.accent).clicked() {
                let mut copy = d.clone();
                copy.name = unique_name(&self.profiles, if d.kind == profiles::Kind::KeyboardMouse { "Keyboard and mouse" } else { "Controller" });
                self.profile_was = copy.name.clone();
                self.profiles.push(copy);
                self.profile_at = Some(self.profiles.len() - 1);
                self.default_at = None;
            }
            ui.add_enabled_ui(false, |ui| layout_editor(ui, t, &mut d, pad_device));
            return;
        }
        let Some(n) = self.profile_at.filter(|&n| n < self.profiles.len()) else {
            ui.label(egui::RichText::new("Choose a layout, or make one.").color(t.weak));
            return;
        };
        layout_editor(ui, t, &mut self.profiles[n], pad_device);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if action(ui, t, Some(Icon::Check), "Save", egui::vec2(120.0, 38.0), t.good).clicked() {
                let saved = profiles::save(&self.profiles[n]);
                self.profile_note = match &saved {
                    Ok(path) => format!("Saved to {}", path.display()),
                    Err(e) => format!("Not saved: {e}"),
                };
                if saved.is_ok() {
                    let (old, new) = (self.profile_was.clone(), self.profiles[n].name.clone());
                    if !old.is_empty() && old != new {
                        for o in std::iter::once(&mut self.s.launch).chain(self.s.titles.iter_mut().filter_map(|t| t.run.as_mut())) {
                            if o.input_profile == old {
                                o.input_profile = new.clone();
                            }
                        }
                        self.dirty = true;
                    }
                    self.profile_was = new;
                    let names: Vec<String> = self.profiles.iter().map(|p| p.name.clone()).collect();
                    profiles::prune(&names);
                }
            }
            if action(ui, t, Some(Icon::Plus), "Duplicate", egui::vec2(140.0, 38.0), t.panel_hi).clicked() {
                let mut copy = self.profiles[n].clone();
                copy.name = unique_name(&self.profiles, &copy.name);
                self.profile_was = copy.name.clone();
                self.profiles.push(copy);
                self.profile_at = Some(self.profiles.len() - 1);
            }
            if action(ui, t, Some(Icon::Trash), "Delete", egui::vec2(120.0, 38.0), t.bad).clicked() {
                profiles::delete(&self.profiles[n].name);
                self.profiles.remove(n);
                let names: Vec<String> = self.profiles.iter().map(|p| p.name.clone()).collect();
                profiles::prune(&names);
                self.profile_at = (!self.profiles.is_empty()).then_some(0);
                self.profile_was = self.profiles.first().map(|p| p.name.clone()).unwrap_or_default();
                self.profile_note = "Deleted.".into();
            }
        });
        if !self.profile_note.is_empty() {
            ui.label(egui::RichText::new(&self.profile_note).color(t.weak));
        }
        let _ = i;
    }

    /// Details: name, cover, program, scripted presses, notes, hidden.
    fn details(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, i: usize) {
        let t = self.theme();
        heading(ui, t, "Details", "What the launcher keeps about this title.");
        ui.horizontal(|ui| {
            self.cover_tile(ctx, ui, i, egui::vec2(150.0, 200.0), 12.0);
            ui.add_space(14.0);
            ui.vertical(|ui| {
                let mut changed = false;
                let tm = &mut self.s.titles[i];
                changed |= option_row(ui, t, "Name", "", |ui| ui.add(egui::TextEdit::singleline(&mut tm.name).desired_width(260.0)).changed());
                changed |= option_row(ui, t, "Cover", "A picture of your own for the wheel.", |ui| {
                    let mut c = false;
                    if ui.button("Choose…").clicked()
                        && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp"]).set_directory(&tm.folder).pick_file()
                    {
                        tm.cover = Some(p);
                        c = true;
                    }
                    if tm.cover.is_some() && ui.button("Clear").clicked() {
                        tm.cover = None;
                        c = true;
                    }
                    c
                });
                let found = programs(&tm.folder);
                let largest = largest_program(&tm.folder);
                let name = |p: &Path| p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let mut opts: Vec<(usize, String)> = vec![(0, largest.as_ref().map_or("none found".into(), |p| format!("{} (the largest)", name(p))))];
                opts.extend(found.iter().enumerate().map(|(k, p)| (k + 1, name(p))));
                let mut at = tm.exe.as_ref().and_then(|e| found.iter().position(|p| p == e)).map_or(0, |k| k + 1);
                let labels: Vec<(usize, &str)> = opts.iter().map(|(k, l)| (*k, l.as_str())).collect();
                if option_row(ui, t, "Program", "The title's executable.", |ui| stepper(ui, t, "program", &mut at, &labels)) {
                    tm.exe = if at == 0 { None } else { found.get(at - 1).cloned() };
                    changed = true;
                }
                changed |= option_row(ui, t, "Scripted presses", "VIbe_KEYS: seconds:key pairs, e.g. 10:Enter,12.5:Enter", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut tm.keys).hint_text("10:Enter,12.5:Enter").desired_width(260.0)).changed()
                });
                changed |= option_row(ui, t, "Hidden", "", |ui| toggle(ui, &mut tm.hidden, "Hide from the wheel").changed());
                option_row(ui, t, "Last warm-up", "", |ui| {
                    ui.label(match (tm.warm_seconds, tm.warm_total) {
                        (Some(s), Some(n)) => format!("{n} shaders in {}", clock(Duration::from_secs_f64(s))),
                        _ => "none yet".into(),
                    });
                    false
                });
                option_row(ui, t, "Folder", "", |ui| {
                    if ui.link(tm.folder.display().to_string()).clicked() {
                        open(&tm.folder);
                    }
                    false
                });
                if changed {
                    self.changed();
                }
            });
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Notes").strong().color(t.text));
        if ui.add(egui::TextEdit::multiline(&mut self.s.titles[i].notes).desired_rows(4).desired_width(f32::INFINITY)).changed() {
            self.changed();
        }
    }

    /// A title's cover, or its initials on a tile in the theme's colours.
    pub(super) fn cover_tile(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, i: usize, size: egui::Vec2, round: f32) -> egui::Response {
        let t = self.theme();
        let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
        self.paint_cover(ctx, ui.painter(), rect, i, round, t);
        r
    }

    pub(super) fn paint_cover(&mut self, ctx: &egui::Context, p: &egui::Painter, rect: egui::Rect, i: usize, round: f32, t: &Theme) {
        let name = self.s.titles[i].name.clone();
        match self.s.titles[i].cover.clone().and_then(|c| self.cover(ctx, &c)) {
            Some(tex) => {
                // Filled like a cover: cropped to the card's shape, not squeezed.
                let [w, h] = tex.size();
                let (img, want) = (w as f32 / h.max(1) as f32, rect.width() / rect.height());
                let uv = if img > want {
                    let k = want / img;
                    egui::Rect::from_min_max(egui::pos2(0.5 - k / 2.0, 0.0), egui::pos2(0.5 + k / 2.0, 1.0))
                } else {
                    let k = img / want;
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.5 - k / 2.0), egui::pos2(1.0, 0.5 + k / 2.0))
                };
                p.add(egui::epaint::RectShape::filled(rect, round, egui::Color32::WHITE).with_texture(tex.id(), uv));
            }
            None => {
                crate::modart::paint(p, rect, &name, "game");
                // Its name across the bottom, on a shade so it reads.
                if rect.height() > 120.0 {
                    let band = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - rect.height() * 0.2), rect.max);
                    p.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: round as u8, se: round as u8 }, egui::Color32::from_black_alpha(140));
                    p.text(band.center(), egui::Align2::CENTER_CENTER, &name, egui::FontId::proportional((rect.height() * 0.06).clamp(12.0, 22.0)), t.text);
                }
            }
        }
    }
}

/// Hides a helper program's console window on Windows.
pub(super) fn hide_window(c: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000);
}

/// One outside-build option's control: a switch for a flag, a stepper for a
/// value with listed choices, else a text box. True if it changed.
fn opt_control(ui: &mut egui::Ui, t: &Theme, o: &buildopts::Opt, values: &mut BTreeMap<String, String>) -> bool {
    let v = values.entry(o.key.clone()).or_default();
    if !o.value {
        let mut on = v == "1";
        if toggle(ui, &mut on, "").changed() {
            *v = if on { "1".into() } else { String::new() };
            return true;
        }
        return false;
    }
    if !o.values.is_empty() {
        let default = if o.default.is_empty() { "Its default".to_owned() } else { format!("Its default ({})", o.default) };
        let mut all: Vec<(usize, &str)> = vec![(0, default.as_str())];
        all.extend(o.values.iter().enumerate().map(|(k, s)| (k + 1, s.as_str())));
        let mut at = o.values.iter().position(|s| s == v).map_or(0, |k| k + 1);
        if stepper(ui, t, ("opt", &o.key), &mut at, &all) {
            *v = if at == 0 { String::new() } else { o.values[at - 1].clone() };
            return true;
        }
        return false;
    }
    let hint = if o.default.is_empty() { "not set" } else { o.default.as_str() };
    ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(230.0)).changed()
}

/// VIbe's graphics options as menu rows. True if one changed.
fn graphics_rows(ui: &mut egui::Ui, t: &Theme, o: &mut LaunchOptions) -> bool {
    let mut c = false;
    c |= option_row(ui, t, "Console profile", "The console the title is told it runs on: it picks its own resolution and memory budget from it.", |ui| {
        stepper(ui, t, "console", &mut o.console, &[Console::ModelX, Console::ModelS].map(|v| (v, v.label())))
    });
    let model_x = o.console == Console::ModelX;
    c |= option_row(ui, t, "Picture", "Model X profile only: 1440p, 1080p upscaled by the title, or the title's 4K output.", |ui| {
        ui.add_enabled_ui(model_x, |ui| stepper(ui, t, "picture", &mut o.picture, &Picture::ALL.map(|m| (m, m.label())))).inner
    });
    c |= option_row(ui, t, "Window", "", |ui| stepper(ui, t, "window", &mut o.window, &[WindowMode::Windowed, WindowMode::Fullscreen].map(|w| (w, w.label()))));
    c |= option_row(ui, t, "DLSS", "NVIDIA's upscaling in place of the title's own. Needs NVIDIA's files.", |ui| {
        stepper(ui, t, "dlss", &mut o.dlss, &DlssMode::ALL.map(|m| (m, m.label())))
    });
    let dlss = o.dlss != DlssMode::Off;
    c |= option_row(ui, t, "DLSS model", "Which of NVIDIA's DLSS models runs.", |ui| {
        ui.add_enabled_ui(dlss, |ui| stepper(ui, t, "preset", &mut o.dlss_preset, &DlssPreset::ALL.map(|p| (p, p.label())))).inner
    });
    c |= option_row(ui, t, "Frame generation", "Frames shown for each rendered. Needs DLSS on. Off and ready: the F1 menu can turn it on.", |ui| {
        ui.add_enabled_ui(dlss, |ui| {
            stepper(ui, t, "framegen", &mut o.framegen, &[(0u8, "Off"), (2, "2x"), (3, "3x"), (4, "4x"), (5, "5x"), (6, "6x")])
        })
        .inner
    });
    if dlss && o.framegen < 2 {
        c |= option_row(ui, t, "Frame generation ready", "Made ready though off, so the F1 menu can turn it on.", |ui| toggle(ui, &mut o.framegen_ready, "").changed());
    }
    c |= option_row(ui, t, "Frame rate cap", "Frames a second at most (30: the title's own rate).", |ui| {
        stepper(ui, t, "fps", &mut o.fps, &[(1000u32, "None"), (120, "120"), (60, "60"), (30, "30")])
    });
    c |= option_row(ui, t, "Texture quality (Experimental!)", "The largest side textures are kept at on the card. Epic keeps every level.", |ui| {
        stepper(ui, t, "texq", &mut o.texture_quality, &Quality::ALL.map(|q| (q, q.label())))
    });
    c |= option_row(ui, t, "Texture filtering (Experimental!)", "The most anisotropic filtering a texture is read with. Epic is the title's own.", |ui| {
        stepper(ui, t, "texf", &mut o.texture_filtering, &Quality::ALL.map(|q| (q, q.label())))
    });
    c |= option_row(ui, t, "Streaming budget", "The budget the title streams textures in, lowered so the card's memory holds it.", |ui| {
        stepper(
            ui,
            t,
            "stream",
            &mut o.stream_budget_mb,
            &[(0u32, "The title's own"), (4000, "4000 MB"), (3500, "3500 MB"), (3000, "3000 MB"), (2500, "2500 MB"), (2000, "2000 MB")],
        )
    });
    // The scale is locked to the DLSS mode's own ratio: a larger scene than the
    // mode takes is handed to DLSS as DLAA, and every upscaling fails.
    let range = switches::scale_range(o.dlss);
    if let Some(r) = &range
        && o.scene_scale != 0
        && !r.contains(&o.scene_scale)
    {
        o.scene_scale = o.scene_scale.clamp(*r.start(), *r.end());
        c = true;
    }
    c |= option_row(
        ui,
        t,
        "Resolution scale (Experimental!)",
        "The scene's size as a share of the output's, at most the DLSS mode's own (Quality 66 %, Balanced 58 %, \
         Performance 50 %): a larger scene is more than the mode's model takes.",
        |ui| {
            ui.add_enabled_ui(range.is_some(), |ui| {
                let mut ch = false;
                let mut own = o.scene_scale != 0;
                if toggle(ui, &mut own, "").changed() {
                    o.scene_scale = if own { range.as_ref().map_or(0, |r| *r.end()) } else { 0 };
                    ch = true;
                }
                if own && let Some(r) = range.clone() {
                    ch |= ui.add(egui::Slider::new(&mut o.scene_scale, r).step_by(1.0).suffix(" %")).changed();
                    if let Some(([w, h], mode)) = switches::scale_outcome(o) {
                        ui.label(egui::RichText::new(format!("{w} x {h}, DLSS {mode}")).color(t.weak));
                    }
                }
                ch
            })
            .inner
        },
    );
    c
}

/// VIbe's build and run options as menu rows.
fn run_rows(ui: &mut egui::Ui, t: &Theme, o: &mut LaunchOptions, root: Option<&Path>, download: &mut bool, heap: &mut crate::heap::Heap) -> bool {
    let mut c = false;
    c |= option_row(
        ui,
        t,
        "Starting switches",
        "What every run starts from. Both run the title's ray tracing: the tested base walks its rays with the PC's ray queries; \
         VIbe play's table adds VIbe's own structure builder (much heavier on the processor).",
        |ui| stepper(ui, t, "base", &mut o.base, &Base::ALL.map(|b| (b, b.label()))),
    );
    if let Some(root) = root {
        // Read from the switches themselves, so it cannot say other than what a run gets.
        let rays = switches::Rays::for_options(root, o);
        option_row(ui, t, "Ray tracing", "From the starting switches and the test groups ticked (\"Without ray tracing\" turns it off).", |ui| {
            badge(ui, if rays.on { "On" } else { "Off" }, if rays.on { t.good } else { t.panel_hi });
            ui.label(egui::RichText::new(rays.label()).color(t.weak));
            false
        });
    }
    c |= option_row(ui, t, "VIbe build", "The release build, or the diagnostics build (captures, the frame recorder).", |ui| {
        stepper(ui, t, "build", &mut o.build, &[Build::Release, Build::Diag].map(|b| (b, b.label())))
    });
    c |= option_row(ui, t, "Build it first", "", |ui| toggle(ui, &mut o.build_first, "").changed());
    c |= option_row(ui, t, "Shader cache", "Warm: every shader translated before the run, so none is mid-game.", |ui| {
        stepper(ui, t, "warm", &mut o.warm, &[(WarmWhen::WhenChanged, "Warm when needed"), (WarmWhen::Always, "Always warm"), (WarmWhen::Never, "Never")])
    });
    option_row(ui, t, "NVIDIA shader heap (Experimental!)", "A setting of the driver for VIbe.exe; Windows asks for permission.", |ui| {
        heap.poll();
        if let Some(root) = root {
            let exe = o.build.exe(root);
            heap.read_once(exe.clone());
            ui.add_enabled_ui(!heap.busy(), |ui| {
                let mut ask = None;
                if ui.selectable_label(!heap.busy() && heap.size.is_none(), "512 MB").clicked() && heap.size.is_some() {
                    ask = Some(crate::heap::Ask::Own);
                }
                for mb in crate::heap::SIZES_MB {
                    if ui.selectable_label(heap.size == Some(mb), format!("{mb} MB")).clicked() && heap.size != Some(mb) {
                        ask = Some(crate::heap::Ask::Size(mb));
                    }
                }
                if let Some(ask) = ask {
                    heap.set(exe, ask);
                }
            });
        }
        false
    });
    c |= option_row(ui, t, "NVIDIA files", "The folder with NVIDIA's Streamline files.", |ui| {
        let mut ch = false;
        let (shown, found) = switches::nvidia_dir(o, root);
        found_label(ui, found);
        if !found && ui.add_enabled(root.is_some(), egui::Button::new("Download")).clicked() {
            *download = true;
        }
        if ui.button("Choose…").on_hover_text(shown.display().to_string()).clicked()
            && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
            o.nvidia_dir = Some(p);
            ch = true;
        }
        if o.nvidia_dir.is_some() && ui.button("Default").clicked() {
            o.nvidia_dir = None;
            ch = true;
        }
        ch
    });
    c |= option_row(ui, t, "Stop after", "0: when the game window is closed.", |ui| ui.add(egui::DragValue::new(&mut o.seconds).range(0..=7200).suffix(" s")).changed());
    c |= option_row(ui, t, "Scripted presses", "Use the title's scripted presses (set under Details).", |ui| toggle(ui, &mut o.use_keys, "").changed());
    c |= option_row(
        ui,
        t,
        "Nsight (Experimental!)",
        "Starts the run under NVIDIA Nsight Graphics (installed from NVIDIA). GPU trace: F11 in the game traces the card's \
         work for 0.7 s with the top-level metrics and shader profiler, again at each press. Frame capture: F11 captures one \
         whole frame (several GB). Into the data folder's nsight folder. Slower while on; F11 must not be bound in the \
         title's keybinds.",
        |ui| {
            use crate::nsight::Mode;
            stepper(ui, t, "nsight", &mut o.nsight, &[Mode::Off, Mode::Trace, Mode::Capture].map(|m| (m, m.label())))
        },
    );
    let diag = o.build == Build::Diag;
    c |= option_row(ui, t, "Save captured frames", "Diagnostics build only.", |ui| ui.add_enabled_ui(diag, |ui| toggle(ui, &mut o.capture, "").changed()).inner);
    if diag && o.capture {
        c |= option_row(ui, t, "  With the world's frames", "", |ui| toggle(ui, &mut o.capture_world, "").changed());
        c |= option_row(ui, t, "  With each frame's targets", "F9 captures the frame after the next.", |ui| toggle(ui, &mut o.capture_targets, "").changed());
    }
    c
}

/// The test groups and one's own switches.
fn test_rows(ui: &mut egui::Ui, t: &Theme, o: &mut LaunchOptions, root: Option<&Path>) -> bool {
    let mut c = false;
    for g in switches::GROUPS {
        let mut on = o.groups.contains(g.id);
        let label = if g.diag { format!("{} (diagnostics build)", g.label) } else { g.label.to_owned() };
        if option_row(ui, t, &label, g.about, |ui| toggle(ui, &mut on, "").changed()) {
            if on {
                o.groups.insert(g.id.to_owned());
            } else {
                o.groups.remove(g.id);
            }
            c = true;
        }
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Your own switches, one NAME=VALUE a line (an empty value turns one off; # starts a comment):").color(t.weak));
    c |= ui.add(egui::TextEdit::multiline(&mut o.custom).desired_rows(3).desired_width(f32::INFINITY).code_editor()).changed();
    if let Some(root) = root {
        egui::CollapsingHeader::new(egui::RichText::new("The starting switches").color(t.weak)).id_salt("base-switches").show(ui, |ui| {
            for (n, v) in switches::base(root, o.base) {
                ui.label(egui::RichText::new(format!("{n}={v}")).monospace().small());
            }
        });
    }
    c
}

/// A layout's editor: each controller input, shown as the controller's own
/// button, and what presses it (a key for a keyboard layout, a button for a
/// controller one); the mouse, the sticks, and combos.
fn layout_editor(ui: &mut egui::Ui, t: &Theme, p: &mut Profile, pad: crate::pad::Device) {
    option_row(ui, t, "Name", "", |ui| ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(260.0)).changed());
    ui.add_space(6.0);
    let keyboard = p.kind == profiles::Kind::KeyboardMouse;
    ui.label(egui::RichText::new(if keyboard { "Each controller input and the key or mouse button that presses it" } else { "Each button and the button it acts as" }).strong().color(t.text));
    let rows: Vec<(String, String)> = if keyboard { p.keys.clone() } else { p.buttons.clone() };
    egui::Grid::new(("binds", &p.name)).num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
        for (n, (target, current)) in rows.iter().enumerate() {
            let label = profiles::TARGETS.iter().find(|(tg, _)| *tg == target.as_str()).map_or(target.as_str(), |(_, l)| *l);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(46.0, 28.0), egui::Sense::hover());
                if let Some(ev) = pad_event(target) {
                    crate::pad::paint_prompt(ui.painter(), rect.center(), pad, ev, 24.0);
                } else {
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, short_target(target), egui::FontId::proportional(13.0), t.text);
                }
                ui.label(egui::RichText::new(label).color(t.text));
            });
            let mut value = current.clone();
            if keyboard {
                let mut at = profiles::KEYS.iter().position(|k| *k == value).map_or(0, |k| k + 1);
                let mut all: Vec<(usize, &str)> = vec![(0, "none")];
                all.extend(profiles::KEYS.iter().enumerate().map(|(k, s)| (k + 1, *s)));
                if stepper(ui, t, ("key", target), &mut at, &all) {
                    value = if at == 0 { String::new() } else { profiles::KEYS[at - 1].to_owned() };
                }
            } else {
                let mut at = profiles::BUTTONS.iter().position(|b| *b == value).unwrap_or(0);
                let all: Vec<(usize, &str)> = profiles::BUTTONS
                    .iter()
                    .enumerate()
                    .map(|(k, b)| (k, profiles::TARGETS.iter().find(|(tg, _)| tg == b).map_or(*b, |(_, l)| *l)))
                    .collect();
                if stepper(ui, t, ("button", target), &mut at, &all) {
                    value = profiles::BUTTONS[at].to_owned();
                }
            }
            if value != *current {
                if keyboard {
                    p.keys[n].1 = value;
                } else {
                    p.buttons[n].1 = value;
                }
            }
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    combos_editor(ui, t, p);
    ui.add_space(8.0);
    if keyboard {
        ui.label(egui::RichText::new("The mouse").strong().color(t.text));
        option_row(ui, t, "Moves", "", |ui| stepper(ui, t, ("mouse-to", &p.name), &mut p.mouse, &MouseTo::ALL.map(|m| (m, m.label()))));
        option_row(ui, t, "Sensitivity", "", |ui| ui.add(egui::Slider::new(&mut p.mouse_sensitivity, 0.1..=5.0).step_by(0.05)).changed());
        option_row(ui, t, "Invert up and down", "", |ui| toggle(ui, &mut p.mouse_invert_y, "").changed());
    }
    ui.label(egui::RichText::new("Sticks").strong().color(t.text));
    option_row(ui, t, "Left stick dead zone", "", |ui| ui.add(egui::Slider::new(&mut p.deadzone_left, 0.0..=0.5).step_by(0.01)).changed());
    option_row(ui, t, "Right stick dead zone", "", |ui| ui.add(egui::Slider::new(&mut p.deadzone_right, 0.0..=0.5).step_by(0.01)).changed());
    option_row(ui, t, "Invert the right stick's up and down", "", |ui| toggle(ui, &mut p.invert_right_y, "").changed());
    option_row(ui, t, "Swap the sticks", "", |ui| toggle(ui, &mut p.swap_sticks, "").changed());
}

/// Combos: several keys (or buttons) held together that press several
/// controller inputs at once (or act as other buttons).
fn combos_editor(ui: &mut egui::Ui, t: &Theme, p: &mut Profile) {
    let keyboard = p.kind == profiles::Kind::KeyboardMouse;
    ui.label(egui::RichText::new("Combos").strong().color(t.text));
    ui.label(
        egui::RichText::new(if keyboard {
            "Keys held together press several controller inputs at once, e.g. Ctrl+W presses LB+RB. Names joined by +."
        } else {
            "Buttons held together act as other buttons, e.g. LB+A acts as Y. Names joined by +."
        })
        .color(t.weak),
    );
    let mut gone = None;
    for (n, (from, to)) in p.combos.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(from).hint_text(if keyboard { "Ctrl+W" } else { "LB+A" }).desired_width(180.0));
            ui.label("→");
            ui.add(egui::TextEdit::singleline(to).hint_text(if keyboard { "LB+RB" } else { "Y" }).desired_width(180.0));
            let ok = combo_ok(from, to, keyboard);
            ui.label(if ok { egui::RichText::new("✔").color(t.good) } else { egui::RichText::new("names not known").color(t.bad) });
            if action(ui, t, Some(Icon::Trash), "", egui::vec2(36.0, 30.0), t.panel_hi).on_hover_text("Remove").clicked() {
                gone = Some(n);
            }
        });
    }
    if let Some(n) = gone {
        p.combos.remove(n);
    }
    if action(ui, t, Some(Icon::Plus), "Add a combo", egui::vec2(170.0, 34.0), t.panel_hi).clicked() {
        p.combos.push((String::new(), String::new()));
    }
}

/// Whether a combo's names are all ones the layer knows.
fn combo_ok(from: &str, to: &str, keyboard: bool) -> bool {
    let known_from = |s: &str| if keyboard { profiles::KEYS.contains(&s) } else { profiles::BUTTONS.contains(&s) };
    let known_to = |s: &str| if keyboard { profiles::TARGETS.iter().any(|(t, _)| *t == s) } else { profiles::BUTTONS.contains(&s) };
    let split = |s: &str| s.split('+').map(str::trim).filter(|x| !x.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let (f, tt) = (split(from), split(to));
    !f.is_empty() && !tt.is_empty() && f.iter().all(|x| known_from(x)) && tt.iter().all(|x| known_to(x))
}

/// The controller event a profile target is drawn as, where it is one.
fn pad_event(target: &str) -> Option<crate::pad::PadEvent> {
    use crate::pad::PadEvent as P;
    Some(match target {
        "A" => P::Accept,
        "B" => P::Back,
        "Y" => P::Options,
        "LB" => P::TabPrev,
        "RB" => P::TabNext,
        "LT" => P::SubPrev,
        "RT" => P::SubNext,
        "MENU" => P::Start,
        "DPAD_UP" => P::Up,
        "DPAD_DOWN" => P::Down,
        "DPAD_LEFT" => P::Left,
        "DPAD_RIGHT" => P::Right,
        _ => return None,
    })
}

fn short_target(target: &str) -> String {
    target.replace("_UP", "↑").replace("_DOWN", "↓").replace("_LEFT", "←").replace("_RIGHT", "→")
}
