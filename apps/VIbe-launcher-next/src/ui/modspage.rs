//! Mods: a title's mods, in the title's settings (its Mods tab) or here,
//! chosen by its cover at the top, on two tabs: the
//! installed ones as a list of cards (a picture, its name, what it does,
//! its switch), and the store, a gallery of the mods on the forge with a
//! green Download beneath each. A mod with no picture gets one made for what
//! it says it does (`crate::modart`).

use std::path::Path;
use std::sync::mpsc::{TryRecvError, channel};

use eframe::egui;

use super::*;

impl App {
    pub(super) fn mods_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let t = self.theme();
        let visible = self.visible();
        if visible.is_empty() {
            heading(ui, t, "Mods", "");
            ui.label(egui::RichText::new("No titles yet: add a library folder in the Library.").color(t.weak));
            return;
        }
        let mut i = self.mods_of.or(self.selected).filter(|s| visible.contains(s)).unwrap_or(visible[0]);
        // The head: the title's covers to choose from, then the two tabs.
        ui.horizontal(|ui| {
            heading(ui, t, "Mods", "");
            ui.add_space(12.0);
            egui::ScrollArea::horizontal().id_salt("mods-titles").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for &k in &visible {
                        let r = self.cover_tile(ctx, ui, k, egui::vec2(42.0, 56.0), 8.0).on_hover_text(&self.s.titles[k].name);
                        if k == i {
                            ui.painter().rect_stroke(r.rect.expand(3.0), 10.0, egui::Stroke::new(3.0_f32, t.accent), egui::StrokeKind::Outside);
                        }
                        focus_ring(ui, &r, r.rect, t);
                        if r.clicked() {
                            i = k;
                        }
                    }
                });
            });
        });
        self.mods_of = Some(i);
        self.title_mods(ctx, ui, i);
    }

    /// A title's mods, on two tabs (Installed and Store): the title's own Mods
    /// tab in its settings, and the Mods page's for the title chosen there.
    pub(super) fn title_mods(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, i: usize) {
        let t = self.theme();
        let name = self.s.titles[i].name.clone();
        let key = self.s.titles[i].folder.display().to_string();
        // What threads of their own have brought.
        if let Some(rx) = &self.mods.list_rx {
            match rx.try_recv() {
                Ok(list) => {
                    self.mods.list = Some(list);
                    self.mods.list_rx = None;
                }
                Err(TryRecvError::Disconnected) => self.mods.list_rx = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
            }
        }
        if let Some(rx) = &self.mods.work_rx {
            match rx.try_recv() {
                Ok(Ok(mut m)) => {
                    m.about = std::mem::take(&mut self.mods.fetching_about);
                    let checked = if m.checked { ", and it matches its release's SHA-256" } else { " (no SHA-256 was given to check it by)" };
                    let dir = mods::folder(self.s.data_root.as_deref(), &name);
                    let entry = self.s.mods.entry(key.clone()).or_default();
                    match self.mods.updating.take().and_then(|f| entry.list.iter().position(|o| o.folder == f)) {
                        // An update: the new folder takes the old one's place,
                        // on or off as it was, and is placed again.
                        Some(n) => {
                            let target = entry.target.trim().to_owned();
                            let old = &mut entry.list[n];
                            m.enabled = old.enabled;
                            if m.about.is_empty() {
                                m.about = old.about.clone();
                            }
                            mods::remove(old, &dir, (!target.is_empty()).then(|| Path::new(&target)));
                            entry.list[n] = m;
                            let placed = if target.is_empty() {
                                String::new()
                            } else {
                                match mods::apply(&mut entry.list, &dir, Path::new(&target)) {
                                    Ok(said) => format!(" {said}."),
                                    Err(e) => format!(" Not placed: {e}."),
                                }
                            };
                            self.mods.note = format!("Updated {}{checked}.{placed}", entry.list[n].name);
                        }
                        None => {
                            self.mods.note = format!("Got {}{checked}. It is off until turned on.", m.name);
                            entry.list.push(m);
                            self.mods.getting = false;
                        }
                    }
                    self.mods.work_rx = None;
                    self.dirty = true;
                }
                Ok(Err((why, page))) => {
                    self.mods.updating = None;
                    self.mods.note = format!("Not fetched: {why}.");
                    open_page(&page);
                    self.mods.work_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.mods.work_rx = None;
                    self.mods.updating = None;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
            }
        }

        let dir = mods::folder(self.s.data_root.as_deref(), &name);
        let busy = self.mods.work_rx.is_some();
        ui.add_space(4.0);
        if let Some(getting) = tab_strip(ui, t, &[(false, "Installed"), (true, "Store")], self.mods.getting, 200.0) {
            self.mods.getting = getting;
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            crate::icons::paint(ui.painter(), r, Icon::Warning, WARN);
            ui.add(egui::Label::new(egui::RichText::new(mods::WARNING).color(WARN).small()).wrap());
        });
        if !self.mods.note.is_empty() {
            ui.label(egui::RichText::new(&self.mods.note).color(t.weak));
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Fetching a mod…");
            });
        }
        ui.add_space(6.0);
        if self.mods.getting {
            self.mods_store(ui, &key, &dir, busy);
        } else {
            self.mods_installed(ui, &name, &key, &dir, busy);
        }
    }

    /// The installed mods: a list of cards, each with its picture, name,
    /// what it does, its files and its switch.
    fn mods_installed(&mut self, ui: &mut egui::Ui, title: &str, key: &str, dir: &Path, busy: bool) {
        let t = self.theme();
        let mut entry = self.s.mods.get(key).cloned().unwrap_or_default();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if action_enabled(ui, t, Some(Icon::Plus), "Add a file", egui::vec2(150.0, 38.0), t.panel_hi, !busy).on_hover_text("A mod's zip or its file, from this PC").clicked()
                && let Some(p) = rfd::FileDialog::new().add_filter("Mods", &["zip", "rar", "7z", "dll", "asi"]).add_filter("Any file", &["*"]).pick_file()
            {
                match mods::add_file(&p, dir, "", &entry.list) {
                    Ok(m) => {
                        self.mods.note = format!("Added {}. It is off until turned on.", m.name);
                        entry.list.push(m);
                        changed = true;
                    }
                    Err(e) => self.mods.note = format!("Not added: {e}."),
                }
            }
            if action(ui, t, Some(Icon::Folder), "Open the mods' folder", egui::vec2(210.0, 38.0), t.panel_hi).clicked() {
                let _ = std::fs::create_dir_all(dir);
                open(dir);
            }
            ui.add_space(12.0);
            ui.label(egui::RichText::new("Another build's mods folder").color(t.weak));
            changed |= ui.add(egui::TextEdit::singleline(&mut entry.target).desired_width(240.0).hint_text("none: VIbe loads them itself")).changed();
            for (label, path) in mods::known_targets() {
                if ui.small_button(label).on_hover_text(path.display().to_string()).clicked() {
                    entry.target = path.display().to_string();
                    changed = true;
                }
            }
            let target = entry.target.trim().to_owned();
            if action_enabled(ui, t, Some(Icon::Check), "Apply", egui::vec2(110.0, 38.0), t.good, !target.is_empty())
                .on_hover_text("Places the mods turned on into that folder and takes out the ones turned off")
                .clicked()
            {
                self.mods.note = match mods::apply(&mut entry.list, dir, Path::new(&target)) {
                    Ok(said) => said,
                    Err(e) => format!("Not applied: {e}"),
                };
                changed = true;
            }
        });
        ui.add_space(8.0);
        if entry.list.is_empty() {
            ui.label(egui::RichText::new(format!("No mods for {title} yet: add a file, or see the Store.")).color(t.weak));
        }
        let mut gone = None;
        let mut update: Option<(String, String, String)> = None;
        egui::ScrollArea::vertical().id_salt("mods-installed").show(ui, |ui| {
            for (n, m) in entry.list.iter_mut().enumerate() {
                card(t).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (pic, _) = ui.allocate_exact_size(egui::vec2(120.0, 84.0), egui::Sense::hover());
                        crate::modart::paint(ui.painter(), pic, &m.name, &m.about);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&m.name).size(17.0).strong().color(t.text));
                                if m.checked {
                                    badge(ui, "SHA-256 checked", t.good.gamma_multiply(0.8));
                                }
                                badge(ui, if m.enabled { "On" } else { "Off" }, if m.enabled { t.good } else { t.panel_hi });
                            });
                            let about = if m.about.is_empty() { "Added from a file." } else { m.about.as_str() };
                            ui.add(egui::Label::new(egui::RichText::new(about).color(t.weak)).wrap());
                            let count = mods::files(&dir.join(&m.folder)).len();
                            let placed = if m.placed.is_empty() { String::new() } else { format!(", {} placed", m.placed.len()) };
                            ui.label(egui::RichText::new(format!("{count} file(s){placed}")).small().color(t.weak));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if action(ui, t, Some(Icon::Trash), "", egui::vec2(40.0, 36.0), t.panel_hi).on_hover_text("Takes its placed files out and deletes its folder").clicked() {
                                gone = Some(n);
                            }
                            if !m.from.is_empty() && action(ui, t, None, "Page", egui::vec2(80.0, 36.0), t.panel_hi).on_hover_text(&m.from).clicked() {
                                open_page(&m.from);
                            }
                            if let Some(repo) = mods::repo_of(m)
                                && action_enabled(ui, t, Some(Icon::Download), "Update", egui::vec2(110.0, 36.0), t.good, !busy)
                                    .on_hover_text("Fetches its newest release (or its source, when it has no release file) and puts it in place of this one")
                                    .clicked()
                            {
                                update = Some((repo, m.folder.clone(), m.about.clone()));
                            }
                            changed |= toggle(ui, &mut m.enabled, "").changed();
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
        if let Some((repo, folder, about)) = update {
            let (tx, rx) = channel();
            self.mods.work_rx = Some(rx);
            self.mods.updating = Some(folder);
            self.mods.note = "Updating…".into();
            self.mods.fetching_about = about;
            let taken = entry.list.clone();
            let dir = dir.to_path_buf();
            std::thread::spawn(move || {
                let _ = tx.send(mods::get(&repo, &dir, &taken));
            });
        }
        if let Some(n) = gone {
            let target = entry.target.trim().to_owned();
            mods::remove(&mut entry.list[n], dir, (!target.is_empty()).then(|| Path::new(&target)));
            entry.list.remove(n);
            changed = true;
        }
        if changed {
            self.s.mods.insert(key.to_owned(), entry);
            self.dirty = true;
        }
    }

    /// The store: the forge's mods as a gallery, each with its picture, its
    /// name and what it does, and a green Download beneath it.
    fn mods_store(&mut self, ui: &mut egui::Ui, key: &str, dir: &Path, busy: bool) {
        let t = self.theme();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.mods.filter).hint_text("Search the store").desired_width(260.0));
            if action_enabled(ui, t, Some(Icon::Refresh), "Read again", egui::vec2(140.0, 34.0), t.panel_hi, self.mods.list_rx.is_none()).clicked() {
                self.mods.list = None;
            }
            if action_enabled(ui, t, None, "Open the forge", egui::vec2(150.0, 34.0), t.panel_hi, mods::FORGE.is_set()).clicked() {
                open_page(&mods::FORGE.to_string());
            }
            ui.label(egui::RichText::new("Credit to the VTLE Project teams and the mods' authors.").small().color(t.weak));
        });
        if self.mods.list.is_none() && self.mods.list_rx.is_none() {
            let (tx, rx) = channel();
            self.mods.list_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(mods::fetch_list());
            });
        }
        ui.add_space(8.0);
        let want = self.mods.filter.trim().to_lowercase();
        let taken: Vec<String> = self.s.mods.get(key).map(|m| m.list.iter().map(|x| x.from.clone()).collect()).unwrap_or_default();
        let mut get = None;
        match &self.mods.list {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading the store…");
                });
            }
            Some(Err(e)) => {
                ui.label(egui::RichText::new(format!("{e}. The forge can still be opened.")).color(WARN));
            }
            Some(Ok(list)) => {
                let shown: Vec<&mods::Listing> = list.iter().filter(|l| want.is_empty() || l.repo.to_lowercase().contains(&want) || l.about.to_lowercase().contains(&want)).collect();
                let (w, h, gap) = (230.0, 300.0, 14.0);
                let full = ui.available_width();
                let columns = ((full + gap) / (w + gap)).floor().max(1.0) as usize;
                egui::ScrollArea::vertical().id_salt("mods-store").show(ui, |ui| {
                    for row in shown.chunks(columns) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for l in row {
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                                let p = ui.painter().clone();
                                p.rect_filled(rect, 16.0, if resp.hovered() { t.panel_hi } else { t.panel });
                                let pic = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 10.0), egui::vec2(w - 20.0, 130.0));
                                let name = l.repo.rsplit('/').next().unwrap_or(&l.repo);
                                crate::modart::paint(&p, pic, name, &l.about);
                                let body = egui::Rect::from_min_max(egui::pos2(rect.left() + 12.0, pic.bottom() + 8.0), egui::pos2(rect.right() - 12.0, rect.bottom() - 56.0));
                                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
                                c.spacing_mut().item_spacing.y = 2.0;
                                if c.add(egui::Label::new(egui::RichText::new(name).size(16.0).strong().color(t.text)).sense(egui::Sense::click())).on_hover_text("Its page").clicked() {
                                    open_page(&l.page());
                                }
                                c.label(egui::RichText::new(format!("by {}", l.repo.split('/').next().unwrap_or(""))).small().color(t.weak));
                                let about = if l.about.is_empty() { "No description given." } else { l.about.as_str() };
                                c.add(egui::Label::new(egui::RichText::new(super::buildmgr::short(about, 90)).color(t.text).size(13.0)).wrap());
                                let b = egui::Rect::from_min_max(egui::pos2(rect.left() + 12.0, rect.bottom() - 48.0), egui::pos2(rect.right() - 12.0, rect.bottom() - 12.0));
                                let mut bu = ui.new_child(egui::UiBuilder::new().max_rect(b));
                                let have = taken.iter().any(|f| f.contains(&l.repo));
                                let label = if have { "Installed" } else { "Download" };
                                if action_enabled(&mut bu, t, Some(if have { Icon::Check } else { Icon::Download }), label, b.size(), t.good, !busy && !have)
                                    .on_hover_text("Fetches the newest release's zip or mod file from its repository")
                                    .clicked()
                                {
                                    get = Some((l.repo.clone(), l.about.clone()));
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                });
            }
        }
        if let Some((repo, about)) = get {
            let (tx, rx) = channel();
            self.mods.work_rx = Some(rx);
            self.mods.note.clear();
            self.mods.fetching_about = about;
            let taken = self.s.mods.get(key).map(|t| t.list.clone()).unwrap_or_default();
            let dir = dir.to_path_buf();
            std::thread::spawn(move || {
                let _ = tx.send(mods::get(&repo, &dir, &taken));
            });
        }
    }
}
