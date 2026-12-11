//! Tools: save backups, as save slots. A title's saves are copied into
//! Vibe-Data's Saves\Backups (by hand, with a label, or before each start),
//! listed newest first, and put back, exported or deleted from there.

use std::path::PathBuf;

use eframe::egui;

use super::*;

impl App {
    /// Where a title's saves are, if its id can be read.
    fn saves_of(&self, i: usize) -> Option<PathBuf> {
        let id = crate::savebackup::title_id(&self.s.titles[i].folder)?;
        let data = self.s.data_dir.clone().or_else(|| settings::local_home().map(|h| h.join("data")))?;
        Some(crate::savebackup::saves_dir(&data, id))
    }

    /// Where a title's backups go.
    fn backups_of(&self, i: usize) -> PathBuf {
        let root = self.s.data_root.clone().map_or_else(|| settings::runs_dir().join("save-backups"), |r| r.join("Saves").join("Backups"));
        crate::savebackup::backups_dir(&root, &self.s.titles[i].name)
    }

    /// Backs up title `i`'s saves now, with `label`; says what came of it.
    pub(super) fn back_up_saves(&mut self, i: usize, label: &str) {
        let Some(saves) = self.saves_of(i) else {
            self.backup_note = format!("{}'s saves were not found: its MicrosoftGame.config gives no title id.", self.s.titles[i].name);
            return;
        };
        self.backup_note = match crate::savebackup::back_up(&saves, &self.backups_of(i), &jobs::stamp(), label) {
            Ok(n) => format!("Backed up {n} files of {}'s saves.", self.s.titles[i].name),
            Err(e) => format!("Not backed up: {e}."),
        };
    }

    pub(super) fn tools_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let t = self.theme();
        heading(ui, t, "Tools", "Save backups work like save slots: keep a copy of a title's saves, and put any one back.");
        let visible = self.visible();
        if visible.is_empty() {
            ui.label(egui::RichText::new("No titles yet: add a library folder in the Library.").color(t.weak));
            return;
        }
        // The titles, as small covers to choose from.
        let mut i = self.selected.filter(|s| visible.contains(s)).unwrap_or(visible[0]);
        egui::ScrollArea::horizontal().id_salt("tools-titles").show(ui, |ui| {
            ui.horizontal(|ui| {
                for &k in &visible {
                    let r = self.cover_tile(ctx, ui, k, egui::vec2(72.0, 96.0), 10.0).on_hover_text(&self.s.titles[k].name);
                    if k == i {
                        ui.painter().rect_stroke(r.rect.expand(3.0), 12.0, egui::Stroke::new(3.0_f32, t.accent), egui::StrokeKind::Outside);
                    }
                    focus_ring(ui, &r, r.rect, t);
                    if r.clicked() {
                        i = k;
                    }
                }
            });
        });
        self.selected = Some(i);
        ui.add_space(10.0);
        let saves = self.saves_of(i);
        let backups = self.backups_of(i);
        let game = jobs::GAME.load(std::sync::atomic::Ordering::Relaxed);
        egui::ScrollArea::vertical().id_salt("tools-page").show(ui, |ui| {
            card(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Folder, t.accent);
                    ui.label(egui::RichText::new(format!("Save backups: {}", self.s.titles[i].name)).size(20.0).strong().color(t.text));
                });
                match &saves {
                    Some(s) => {
                        let have = s.is_dir();
                        option_row(ui, t, "Its saves", "Where VIbe keeps this title's saves.", |ui| {
                            if have {
                                ui.label(egui::RichText::new(size_text(crate::savebackup::size(s))).color(t.weak));
                                if ui.link(s.display().to_string()).clicked() {
                                    open(s);
                                }
                            } else {
                                ui.label(egui::RichText::new("none yet (the title has not saved)").color(t.weak));
                            }
                            false
                        });
                    }
                    None => {
                        ui.label(egui::RichText::new("This title's id was not found (no MicrosoftGame.config in its folder), so its saves can't be found.").color(WARN));
                    }
                }
                option_row(ui, t, "Backups are kept in", "", |ui| {
                    if ui.link(backups.display().to_string()).clicked() {
                        let _ = std::fs::create_dir_all(&backups);
                        open(&backups);
                    }
                    false
                });
                let mut on = self.s.backup_on_launch;
                if option_row(ui, t, "Back up before every start", "Each title's saves are copied before it starts.", |ui| toggle(ui, &mut on, "").changed()) {
                    self.s.backup_on_launch = on;
                    self.changed();
                }
                ui.add_space(6.0);
                let can = saves.as_ref().is_some_and(|s| s.is_dir());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.backup_label).hint_text("A label (optional), e.g. Chapter 3").desired_width(280.0));
                    if action_enabled(ui, t, Some(Icon::Plus), "Back up now", egui::vec2(170.0, 38.0), t.good, can).clicked() {
                        let label = std::mem::take(&mut self.backup_label);
                        self.back_up_saves(i, label.trim());
                    }
                });
                if !self.backup_note.is_empty() {
                    ui.label(egui::RichText::new(&self.backup_note).color(t.weak));
                }
            });
            ui.add_space(12.0);
            let all = crate::savebackup::list(&backups);
            if all.is_empty() {
                ui.label(egui::RichText::new("No backups yet.").color(t.weak));
            }
            let mut restore = None;
            let mut export = None;
            for b in &all {
                card(t).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            let label = if b.label.is_empty() { "Backup".to_owned() } else { b.label.clone() };
                            ui.label(egui::RichText::new(label).size(16.5).strong().color(t.text));
                            ui.label(egui::RichText::new(format!("{}  ·  {}", crate::savebackup::readable(&b.stamp), size_text(b.bytes))).color(t.weak));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.confirm_delete.as_ref() == Some(&b.dir) {
                                if action(ui, t, None, "Keep it", egui::vec2(100.0, 36.0), t.panel_hi).clicked() {
                                    self.confirm_delete = None;
                                }
                                if action(ui, t, Some(Icon::Trash), "Delete for good", egui::vec2(170.0, 36.0), t.bad).clicked() {
                                    let _ = std::fs::remove_dir_all(&b.dir);
                                    self.confirm_delete = None;
                                    self.backup_note = "Deleted.".into();
                                }
                            } else {
                                if action(ui, t, Some(Icon::Trash), "", egui::vec2(40.0, 36.0), t.panel_hi).on_hover_text("Delete this backup").clicked() {
                                    self.confirm_delete = Some(b.dir.clone());
                                }
                                if action(ui, t, Some(Icon::Export), "Export", egui::vec2(120.0, 36.0), t.panel_hi).on_hover_text("As a .zip").clicked() {
                                    export = Some(b.clone());
                                }
                                let r = action_enabled(ui, t, Some(Icon::Refresh), "Put back", egui::vec2(130.0, 36.0), t.accent, !game && saves.is_some());
                                if game {
                                    r.on_disabled_hover_text("Close the game first.");
                                } else if r.on_hover_text("The saves there now are backed up first.").clicked() {
                                    restore = Some(b.clone());
                                }
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            if let (Some(b), Some(s)) = (restore, &saves) {
                self.backup_note = match crate::savebackup::restore(&b, s, &backups, &jobs::stamp()) {
                    Ok(()) => format!("Put back the backup of {}. The saves that were there are a backup now.", crate::savebackup::readable(&b.stamp)),
                    Err(e) => format!("Not put back: {e}."),
                };
            }
            if let Some(b) = export {
                let name = format!("{} saves {}.zip", crate::mods::safe(&self.s.titles[i].name), b.stamp);
                if let Some(to) = rfd::FileDialog::new().set_file_name(&name).add_filter("Zip", &["zip"]).save_file() {
                    self.export_zip(&b.dir, &to, &format!("Export: {name}"));
                }
            }
        });
    }

    /// Zips `from` (its contents) into `to` with Windows' own tar, as a job.
    pub(super) fn export_zip(&mut self, from: &std::path::Path, to: &std::path::Path, title: &str) {
        let args = vec!["-a".into(), "-c".into(), "-f".into(), to.display().to_string(), "-C".into(), from.display().to_string(), ".".into()];
        let work = Work::Program { program: "tar.exe".into(), args, log: "export".into(), alone: false };
        let plan = Plan { title: title.to_owned(), root: from.to_path_buf(), steps: vec![(format!("Zipping into {}", to.display()), work)], capture_dir: None };
        self.start(plan);
        self.dl_note = format!("Exporting to {}: the activity dock shows it.", to.display());
    }
}
