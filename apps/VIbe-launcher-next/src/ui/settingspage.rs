//! Settings: nothing about a single title here (that is in each title's
//! Options). Four tabs: Paths (the folders the launcher and VIbe use),
//! Partitioning (which drive holds what, and the room left), Setup Guides
//! (the steps for the tricky parts), and Themes (ten looks, the window and
//! the start-up mark).

use eframe::egui;

use super::*;

impl App {
    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        heading(ui, t, "Settings", "The launcher's own: where things are kept, the drives, setup steps and the look.");
        let tabs: Vec<(SettingsTab, &str)> = SettingsTab::ALL.iter().map(|s| (*s, s.label())).collect();
        if let Some(s) = tab_strip(ui, t, &tabs, self.settings_tab, 170.0) {
            self.settings_tab = s;
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt(("settings", self.settings_tab)).show(ui, |ui| {
            sheet(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match self.settings_tab {
                    SettingsTab::Updates => self.updates_page(ui),
                    SettingsTab::Paths => self.paths(ui),
                    SettingsTab::Partitioning => self.partitioning(ui),
                    SettingsTab::Guides => self.guides(ui),
                    SettingsTab::Themes => self.themes(ui),
                }
            });
        });
    }

    fn paths(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let mut changed = false;
        heading(ui, t, "Paths", "Every path should be outside the VIbe source folder; nothing about your titles is kept in it.");
        changed |= option_row(ui, t, "VIbe source folder", "The folder with .VIbe-root, Cargo.toml and target\\ in it: VIbe's build.", |ui| {
            let mut c = false;
            ui.label(egui::RichText::new(self.s.root().map_or("not found".into(), |r| r.display().to_string())).color(t.weak));
            if ui.button("Choose…").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                if settings::is_root(&p) {
                    self.translator = Some(switches::translator_switches(&p));
                    self.s.repo_root = Some(p);
                    self.message.clear();
                    c = true;
                } else {
                    self.message = format!("{} has no .VIbe-root in it: choose the VIbe folder itself.", p.display());
                }
            }
            c
        });
        changed |= option_row(
            ui,
            t,
            "Vibe-Data",
            "One folder for what VIbe and the launcher keep: Games, Cache, Saves, Captures, Builds, Mods, Downloads, Logs. Making it moves and deletes nothing.",
            |ui| {
                let mut c = false;
                match &self.s.data_root {
                    Some(root) => {
                        if ui.link(root.display().to_string()).clicked() {
                            open(root);
                        }
                        found_label(ui, root.is_dir());
                    }
                    None => {
                        ui.label(egui::RichText::new("not made yet").color(t.weak));
                    }
                }
                if ui.button(if self.s.data_root.is_some() { "Make elsewhere…" } else { "Make it…" }).clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    c |= self.make_data_tree(&p);
                }
                c
            },
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Library folders").strong().color(t.text));
        let mut remove = None;
        for (n, d) in self.s.library_dirs.iter().enumerate() {
            option_row(ui, t, &d.display().to_string(), "", |ui| {
                if ui.button("Remove").clicked() {
                    remove = Some(n);
                }
                false
            });
        }
        if let Some(n) = remove {
            let gone = self.s.library_dirs.remove(n);
            self.s.titles.retain(|x| !x.folder.starts_with(&gone));
            self.selected = None;
            self.editing = None;
            changed = true;
        }
        if action(ui, t, Some(Icon::Plus), "Add Library Folder", egui::vec2(220.0, 36.0), t.accent).clicked()
            && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
            self.s.library_dirs.push(p);
            self.s.rescan();
            changed = true;
        }
        ui.add_space(6.0);
        let data = self.s.data_root.clone();
        for (label, which, about, inside) in [
            ("Shader cache", 0, "VIbe_CACHE_DIR: translated shaders and pipelines.", "Cache"),
            ("Save data", 1, "VIbe_DATA_DIR: what titles save. Moving it starts the saves afresh there (back them up first, Tools).", "Saves"),
        ] {
            let slot = if which == 0 { &mut self.s.cache_dir } else { &mut self.s.data_dir };
            changed |= option_row(ui, t, label, about, |ui| {
                let mut c = false;
                ui.label(egui::RichText::new(slot.as_ref().map_or("as VIbe.toml says".into(), |p| p.display().to_string())).color(t.weak));
                if ui.button("Choose…").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    *slot = Some(p);
                    c = true;
                }
                if let Some(there) = data.as_ref().map(|d| d.join(inside))
                    && slot.as_ref() != Some(&there)
                    && ui.button(format!("Use Vibe-Data\\{inside}")).clicked()
                {
                    *slot = Some(there);
                    c = true;
                }
                if slot.is_some() && ui.button("Default").clicked() {
                    *slot = None;
                    c = true;
                }
                c
            });
        }
        let root = self.s.root();
        changed |= option_row(ui, t, "NVIDIA files", "The folder with NVIDIA's Streamline files, for every title.", |ui| {
            let mut c = false;
            let (dir, found) = switches::nvidia_dir(&self.s.launch, root.as_deref());
            ui.label(egui::RichText::new(dir.display().to_string()).color(t.weak));
            found_label(ui, found);
            if ui.button("Choose…").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                self.s.launch.nvidia_dir = Some(p);
                c = true;
            }
            if self.s.launch.nvidia_dir.is_some() && ui.button("Default").clicked() {
                self.s.launch.nvidia_dir = None;
                c = true;
            }
            c
        });
        option_row(ui, t, "Logs", "Each run's and each job's output.", |ui| {
            let dir = settings::runs_dir();
            if ui.link(dir.display().to_string()).clicked() {
                let _ = std::fs::create_dir_all(&dir);
                open(&dir);
            }
            false
        });
        if changed {
            self.changed();
        }
    }

    fn partitioning(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        heading(
            ui,
            t,
            "Partitioning",
            "Which drive holds what. The shader cache and the titles load fastest from an SSD; saves and logs can live anywhere.",
        );
        let drives = crate::drives::list();
        let cache = self.s.cache_dir.clone().or_else(|| settings::local_home().map(|h| h.join("cache")));
        let holds = |p: Option<&std::path::Path>| p.and_then(|p| crate::drives::of(p, &drives));
        let mut placed: Vec<Vec<&str>> = vec![Vec::new(); drives.len()];
        for (what, path) in [
            ("Vibe-Data", self.s.data_root.as_deref()),
            ("Shader cache", cache.as_deref()),
            ("Saves", self.s.data_dir.as_deref()),
            ("VIbe source", self.s.root().as_deref().map(|_| std::path::Path::new(""))),
        ] {
            if let Some(n) = holds(path) {
                placed[n].push(what);
            }
        }
        if let Some(r) = self.s.root()
            && let Some(n) = crate::drives::of(&r, &drives)
        {
            placed[n].retain(|w| *w != "VIbe source");
            placed[n].push("VIbe source");
        }
        for d in self.s.library_dirs.clone() {
            if let Some(n) = crate::drives::of(&d, &drives) {
                placed[n].push("Library");
            }
        }
        let mut make_at = None;
        let mut cache_at = None;
        for (n, d) in drives.iter().enumerate() {
            card(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Folder, t.accent);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(d.root.display().to_string()).size(18.0).strong().color(t.text));
                        let used = d.total.saturating_sub(d.free);
                        meter(ui, used as f32 / d.total.max(1) as f32, 360.0, if d.free < d.total / 10 { t.bad } else { t.accent });
                        ui.label(egui::RichText::new(format!("{} free of {}", size_text(d.free), size_text(d.total))).color(t.weak));
                        let mut what: Vec<&str> = placed[n].clone();
                        what.dedup();
                        if !what.is_empty() {
                            ui.label(egui::RichText::new(format!("Holds: {}", what.join(", "))).color(t.text));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action(ui, t, None, "Shader cache here", egui::vec2(170.0, 34.0), t.panel_hi).on_hover_text("Uses <drive>\\Vibe-Data\\Cache from the next run on").clicked() {
                            cache_at = Some(d.root.clone());
                        }
                        if action(ui, t, None, "Vibe-Data here", egui::vec2(150.0, 34.0), t.panel_hi).on_hover_text("Makes <drive>\\Vibe-Data with its empty folders").clicked() {
                            make_at = Some(d.root.clone());
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        if let Some(root) = make_at {
            self.make_data_tree(&root.join("Vibe-Data"));
            self.changed();
        }
        if let Some(root) = cache_at {
            let dir = root.join("Vibe-Data").join("Cache");
            let _ = std::fs::create_dir_all(&dir);
            self.s.cache_dir = Some(dir);
            self.message = "The shader cache moves for the next run; the old one stays where it was (the Download Manager shows it).".into();
            self.changed();
        }
    }

    fn guides(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        heading(ui, t, "Setup Guides", "Step by step, for the parts that need a hand.");
        for (title, steps) in GUIDES {
            egui::CollapsingHeader::new(egui::RichText::new(*title).size(17.0).strong().color(t.text)).id_salt(("guide", *title)).show(ui, |ui| {
                for (n, s) in steps.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        badge(ui, &(n + 1).to_string(), t.accent);
                        ui.add(egui::Label::new(egui::RichText::new(*s).color(t.text)).wrap());
                    });
                    ui.add_space(3.0);
                }
            });
            ui.add_space(4.0);
        }
    }

    fn themes(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        heading(ui, t, "Themes", "Ten looks for the launcher, each with its own background.");
        let (w, h, gap) = (220.0, 124.0, 14.0);
        let columns = ((ui.available_width() + gap) / (w + gap)).floor().max(1.0) as usize;
        let time = ui.input(|i| i.time);
        let mut picked = None;
        for row in (0..crate::theme::THEMES.len()).collect::<Vec<_>>().chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &k in row {
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, h + 26.0), egui::Sense::click());
                    let pic = egui::Rect::from_min_size(rect.min, egui::vec2(w, h));
                    let p = ui.painter().with_clip_rect(pic);
                    crate::theme::paint_background(&p, pic, k, if self.s.still_background { 0.0 } else { time });
                    let th = &crate::theme::THEMES[k];
                    // Its accent as a chip, so the colours show too.
                    p.rect_filled(egui::Rect::from_min_size(pic.left_bottom() + egui::vec2(10.0, -22.0), egui::vec2(36.0, 12.0)), 6.0, th.accent);
                    let on = self.s.theme % crate::theme::THEMES.len() == k;
                    ui.painter().rect_stroke(pic, 12.0, egui::Stroke::new(if on { 3.0_f32 } else { 1.0 }, if on { th.accent } else { egui::Color32::from_white_alpha(30) }), egui::StrokeKind::Outside);
                    focus_ring(ui, &r, pic, t);
                    ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 10.0), egui::Align2::CENTER_CENTER, th.name, egui::FontId::proportional(14.0), if on { t.text } else { t.weak });
                    if r.clicked() {
                        picked = Some(k);
                    }
                }
            });
            ui.add_space(gap);
        }
        if let Some(k) = picked {
            self.s.theme = k;
            self.changed();
        }
        ui.add_space(6.0);
        let mut changed = false;
        let mut still = self.s.still_background;
        changed |= option_row(ui, t, "Still background", "The background stands still (less for the card to draw).", |ui| toggle(ui, &mut still, "").changed());
        self.s.still_background = still;
        let mut full = !self.s.windowed;
        if option_row(ui, t, "Fullscreen", "The launcher fills the screen; Shut Down closes it. Off: a window. The button beside Shut Down and F11 do the same.", |ui| toggle(ui, &mut full, "").changed()) {
            self.set_fullscreen(ui.ctx(), full);
            changed = true;
        }
        let mut mark = !self.s.no_splash;
        if option_row(ui, t, "Start-up mark", "The VIbe mark over the game's window for three seconds as it starts.", |ui| toggle(ui, &mut mark, "").changed()) {
            self.s.no_splash = !mark;
            changed = true;
        }
        if changed {
            self.changed();
        }
    }
}

/// The setup guides: a title and its steps.
const GUIDES: &[(&str, &[&str])] = &[
    (
        "Getting started",
        &[
            "Your VIbe folder and its empty Vibe-Data were made on the first start (Paths shows where).",
            "Put each title's folder in Vibe-Data\\Games, or press Add Library Folder in the Library for a folder holding them.",
            "Press Launch on the wheel. The first start translates the title's shaders, which takes a while once.",
        ],
    ),
    (
        "NVIDIA DLSS and frame generation",
        &[
            "Open the Download Manager, Needed, and press Download beside NVIDIA files (from NVIDIA's own GitHub).",
            "In a title's Options, Graphics, set DLSS (Quality is a good start).",
            "Frame generation needs an RTX 40 or newer; on RTX 30 and 20 it needs the DLSSG SM86 package (next guide).",
        ],
    ),
    (
        "The DLSSG SM86 package (RTX 30 and 20)",
        &[
            "Get the package from its own release page and unzip it.",
            "Copy version.dll, dlssg_sm86.ini and the dlssg_sm86 folder into nvidia-sdk\\DLSSG in the VIbe source folder.",
            "For INT8 upscaling, tick \"DLSS upscaling on INT8 kernels\" in a title's Build Options; the launcher writes the package's settings before each run.",
            "F7 in play switches between INT8 and NVIDIA's own upscaling to compare.",
        ],
    ),
    (
        "Building VIbe and other builds",
        &[
            "Install Git, Rust (rustup, the stable toolchain) and the Visual Studio Build Tools with \"Desktop development with C++\" (Download Manager, Needed, has each page).",
            "Build Manager, VIbe: Release build. It takes a few minutes the first time.",
            "For another build: Add To Launcher on its card downloads and builds it; it then shows in each title's Build choice.",
        ],
    ),
    (
        "Controllers",
        &[
            "Xbox controllers work as they are. PlayStation 5 controllers are read straight over USB or Bluetooth.",
            "With Steam Input or DS4Windows running, a PlayStation controller can show twice: turn one of them off.",
            "Keybinds in a title's Options make layouts for a keyboard and mouse or a controller, with combos.",
            "The launcher itself: the d-pad or stick moves, A selects, B goes back, LB and RB change pages.",
        ],
    ),
    (
        "Resizable BAR",
        &[
            "It lets the processor write straight into the card's memory, which one test switch uses.",
            "Turn on \"Above 4G decoding\" and \"Re-Size BAR support\" in the PC's firmware (BIOS/UEFI) settings.",
            "The NVIDIA Control Panel's System Information shows Resizable BAR: Yes once it is on.",
        ],
    ),
    (
        "Moving Vibe-Data or the shader cache",
        &[
            "Back up your saves first (Tools).",
            "Settings, Partitioning: press \"Vibe-Data here\" or \"Shader cache here\" on the drive you want.",
            "Copy what you want to keep from the old folders (the Download Manager shows them), then delete the old ones yourself.",
        ],
    ),
    (
        "Mods for other builds",
        &[
            "Mods, Installed: set \"Another build's mods folder\" to that build's own (its page in the Build Manager names it).",
            "Turn the mods on, then press Apply to place them there.",
        ],
    ),
];
