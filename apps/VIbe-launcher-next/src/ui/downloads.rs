//! The Download Manager: what the launcher holds on disk, named and
//! described, sorted into Builds, Shaders, NVIDIA and AMD files, Mods and
//! Logs, each with its size and a way out in the format that suits it (a
//! .zip of a folder, a copy of a log); and first, what is still needed, with
//! one click where it can be fetched and the steps where it can't.

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;

use eframe::egui;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Needed,
    Builds,
    Shaders,
    Gpu,
    Mods,
    Logs,
}

impl Kind {
    const ALL: [Kind; 6] = [Kind::Needed, Kind::Builds, Kind::Shaders, Kind::Gpu, Kind::Mods, Kind::Logs];
    fn label(self) -> &'static str {
        match self {
            Kind::Needed => "Needed",
            Kind::Builds => "Builds",
            Kind::Shaders => "Shaders",
            Kind::Gpu => "NVIDIA / AMD",
            Kind::Mods => "Mods",
            Kind::Logs => "Logs",
        }
    }
}

/// One thing on disk.
#[derive(Clone, Debug)]
pub(super) struct Item {
    kind: Kind,
    name: String,
    about: String,
    path: PathBuf,
    bytes: u64,
    /// A file (a log) rather than a folder.
    file: bool,
}

impl App {
    pub(super) fn download_manager(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        // The list is looked through on a thread of its own (sizes take a moment).
        if let Some(rx) = &self.dl_scan {
            match rx.try_recv() {
                Ok(items) => {
                    self.dl_items = items;
                    self.dl_scan = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(200)),
                Err(_) => self.dl_scan = None,
            }
        } else if self.dl_items.is_empty() {
            self.scan_downloads(ui.ctx());
        }
        ui.horizontal(|ui| {
            heading(ui, t, "Download Manager", "What the launcher holds, and what is still needed.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_enabled(ui, t, Some(Icon::Refresh), "Look again", egui::vec2(150.0, 36.0), t.panel_hi, self.dl_scan.is_none()).clicked() {
                    self.scan_downloads(ui.ctx());
                }
                if self.dl_scan.is_some() {
                    ui.spinner();
                }
            });
        });
        let tabs: Vec<(Kind, &str)> = Kind::ALL.iter().map(|k| (*k, k.label())).collect();
        if let Some(k) = tab_strip(ui, t, &tabs, self.dl_kind, 150.0) {
            self.dl_kind = k;
        }
        ui.add_space(8.0);
        if !self.dl_note.is_empty() {
            ui.label(egui::RichText::new(&self.dl_note).color(t.weak));
        }
        egui::ScrollArea::vertical().id_salt("downloads").show(ui, |ui| {
            if self.dl_kind == Kind::Needed {
                self.needed(ui);
                return;
            }
            let items: Vec<Item> = self.dl_items.iter().filter(|i| i.kind == self.dl_kind).cloned().collect();
            if items.is_empty() {
                ui.label(egui::RichText::new(if self.dl_scan.is_some() { "Looking…" } else { "Nothing here yet." }).color(t.weak));
            }
            let total: u64 = items.iter().map(|i| i.bytes).sum();
            if !items.is_empty() {
                ui.label(egui::RichText::new(format!("{} items, {}", items.len(), size_text(total))).color(t.weak));
            }
            for it in items {
                card(t).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                        let icon = match it.kind {
                            Kind::Builds => Icon::Build,
                            Kind::Shaders => Icon::Cpu,
                            Kind::Gpu => Icon::Download,
                            Kind::Mods => Icon::Solder,
                            Kind::Logs => Icon::Info,
                            Kind::Needed => Icon::Warning,
                        };
                        crate::icons::paint(ui.painter(), r, icon, t.accent);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&it.name).size(16.5).strong().color(t.text));
                            ui.label(egui::RichText::new(&it.about).color(t.weak));
                            ui.label(egui::RichText::new(format!("{}  ·  {}", size_text(it.bytes), it.path.display())).small().color(t.weak));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (label, ext) = if it.file { ("Save a copy", "log") } else { ("Export .zip", "zip") };
                            if action(ui, t, Some(Icon::Export), label, egui::vec2(150.0, 36.0), t.panel_hi).clicked() {
                                let base = it.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "export".into());
                                let name = if it.file { base } else { format!("{} {}.{ext}", crate::mods::safe(&it.name), jobs::stamp()) };
                                if let Some(to) = rfd::FileDialog::new().set_file_name(&name).save_file() {
                                    if it.file {
                                        self.dl_note = match std::fs::copy(&it.path, &to) {
                                            Ok(_) => format!("Saved a copy at {}.", to.display()),
                                            Err(e) => format!("Not saved: {e}."),
                                        };
                                    } else {
                                        self.export_zip(&it.path, &to, &format!("Export: {}", it.name));
                                    }
                                }
                            }
                            if action(ui, t, Some(Icon::Folder), "Open", egui::vec2(110.0, 36.0), t.panel_hi).clicked() {
                                open(&it.path);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    /// Looks through what the launcher holds, on a thread of its own.
    fn scan_downloads(&mut self, ctx: &egui::Context) {
        let root = self.s.root();
        let data = self.s.data_root.clone();
        let cache = self.s.cache_dir.clone().or_else(|| settings::local_home().map(|h| h.join("cache")));
        let nvidia = switches::nvidia_dir(&self.s.launch, root.as_deref()).0;
        let titles: Vec<String> = self.s.titles.iter().map(|t| t.name.clone()).collect();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan(root.as_deref(), data.as_deref(), cache.as_deref(), &nvidia, &titles));
            ctx.request_repaint();
        });
        self.dl_scan = Some(rx);
    }

    /// What is still needed: each with its state, a one-click download
    /// where the launcher can fetch it, and the steps where it can't.
    fn needed(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let root = self.s.root();
        let (nvidia, found) = switches::nvidia_dir(&self.s.launch, root.as_deref());
        let downloading = self.running(NVIDIA_JOB);
        let mut get_nvidia = false;
        let need = |ui: &mut egui::Ui, name: &str, about: &str, have: bool, add: &mut dyn FnMut(&mut egui::Ui)| {
            card(t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, if have { Icon::Check } else { Icon::Warning }, if have { t.good } else { WARN });
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(name).size(16.5).strong().color(t.text));
                        ui.label(egui::RichText::new(about).color(t.weak));
                        add(ui);
                    });
                });
            });
            ui.add_space(6.0);
        };
        need(
            ui,
            "NVIDIA files (DLSS, frame generation)",
            "NVIDIA's Streamline files, about 70 MB, from NVIDIA's own GitHub into nvidia-sdk in the VIbe folder.",
            found,
            &mut |ui| {
                ui.horizontal(|ui| {
                    if found {
                        ui.label(egui::RichText::new(nvidia.display().to_string()).small().color(t.weak));
                    } else if downloading {
                        ui.spinner();
                        ui.label("Downloading…");
                    } else if action_enabled(ui, t, Some(Icon::Download), "Download", egui::vec2(160.0, 36.0), t.good, root.is_some()).clicked() {
                        get_nvidia = true;
                    }
                });
            },
        );
        let programs = self.programs.clone();
        for (name, have, page, steps) in [
            (
                "Git",
                programs.as_ref().map(|p| p.git.is_some()),
                update::GIT_PAGE,
                "1. Download Git for Windows from its page.  2. Run the installer with its defaults.  3. Press Look again here.",
            ),
            (
                "Rust",
                programs.as_ref().map(|p| p.cargo.is_some()),
                update::RUST_PAGE,
                "1. Download rustup-init.exe from rustup.rs.  2. Run it and take the default (stable) toolchain.  3. Restart the launcher.",
            ),
        ] {
            let have = have.unwrap_or(false);
            need(ui, name, "Needed to build VIbe and the builds in the Build Manager. It has its own installer.", have, &mut |ui| {
                if !have {
                    ui.label(egui::RichText::new(steps).color(t.text));
                    if action(ui, t, None, "Open its page", egui::vec2(160.0, 34.0), t.panel_hi).on_hover_text(page).clicked() {
                        open_page(page);
                    }
                }
            });
        }
        let vs = builds::catalog().iter().flat_map(|p| p.needs.iter()).find(|n| n.name.starts_with("Visual Studio"));
        if let Some(vs) = vs {
            let have = builds::have(vs);
            need(ui, "Visual Studio Build Tools", "The C++ build tools Rust uses on Windows.", have, &mut |ui| {
                if !have {
                    ui.label(egui::RichText::new(
                        "1. Download the Build Tools from its page.  2. In the installer tick \"Desktop development with C++\".  3. Install, then restart the launcher.",
                    ).color(t.text));
                    if action(ui, t, None, "Open its page", egui::vec2(160.0, 34.0), t.panel_hi).clicked() {
                        open_page(vs.page);
                    }
                }
            });
        }
        let dlssg = root.as_ref().map(|r| crate::dlssg::source(r));
        let have_dlssg = dlssg.as_ref().is_some_and(|d| d.join("version.dll").is_file());
        need(
            ui,
            "DLSSG SM86 package (optional, RTX 30 and 20)",
            "Frame generation and INT8 upscaling on RTX 30/20 cards. It is not downloaded by the launcher.",
            have_dlssg,
            &mut |ui| {
                if !have_dlssg {
                    ui.label(egui::RichText::new(format!(
                        "1. Get the package from its own release page.  2. Unzip it.  3. Copy version.dll, dlssg_sm86.ini and the dlssg_sm86 folder into {}.  4. Tick \"DLSS upscaling on INT8 kernels\" in a title's Build Options.",
                        dlssg.as_ref().map_or("nvidia-sdk\\DLSSG in the VIbe folder".into(), |d| d.display().to_string())
                    )).color(t.text));
                }
            },
        );
        need(ui, "AMD files", "VIbe needs no files of AMD's: AMD cards run without any download.", true, &mut |_| {});
        if get_nvidia {
            self.download_nvidia();
        }
        if self.programs.is_none() && self.looking.is_none() {
            self.look(ui.ctx(), false, false);
        }
    }
}

/// Every item on disk the Download Manager shows.
fn scan(root: Option<&Path>, data: Option<&Path>, cache: Option<&Path>, nvidia: &Path, titles: &[String]) -> Vec<Item> {
    let size = crate::savebackup::size;
    let mut out = Vec::new();
    let mut folder = |kind: Kind, name: String, about: String, path: PathBuf| {
        if path.exists() {
            out.push(Item { kind, name, about, bytes: size(&path), path, file: false });
        }
    };
    if let Some(root) = root {
        for (b, about) in [("release", "VIbe's release build: the programs a run starts."), ("diag", "VIbe's diagnostics build: captures and the frame recorder.")] {
            folder(Kind::Builds, format!("VIbe ({b})"), about.into(), root.join("target").join(b));
        }
    }
    if let Some(data) = data {
        for p in builds::catalog() {
            folder(Kind::Builds, p.name.to_owned(), format!("{}'s source and build, by {}.", p.name, p.author), builds::folder(data, p.id));
        }
        for t in titles {
            folder(Kind::Mods, format!("{t}'s mods"), "The mods kept for this title, each in a folder of its own.".into(), crate::mods::folder(Some(data), t));
        }
        folder(Kind::Gpu, "Downloaded NVIDIA files".into(), "NVIDIA files kept in Vibe-Data.".into(), data.join("Downloads").join("NVIDIA"));
        folder(Kind::Gpu, "Downloaded AMD files".into(), "AMD files kept in Vibe-Data.".into(), data.join("Downloads").join("AMD"));
    }
    if let Some(cache) = cache {
        for (part, about) in [
            ("shaders", "Translated shaders: made once per shader, so later runs start faster."),
            ("pipelines", "Pipelines made ahead, so no stutter when one is first drawn."),
            ("images", "Derived pictures VIbe keeps."),
        ] {
            folder(Kind::Shaders, format!("Shader cache: {part}"), about.into(), cache.join(part));
        }
    }
    folder(Kind::Gpu, "NVIDIA Streamline files".into(), "DLSS and frame generation, from NVIDIA's own GitHub.".into(), nvidia.to_path_buf());
    if let Some(root) = root {
        folder(Kind::Gpu, "DLSSG SM86 package".into(), "Frame generation and INT8 upscaling on RTX 30/20.".into(), crate::dlssg::source(root));
    }
    // Logs: each run's and each job's, newest first.
    let runs = settings::runs_dir();
    if let Ok(entries) = std::fs::read_dir(&runs) {
        let mut logs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).collect();
        logs.sort();
        logs.reverse();
        for p in logs.into_iter().take(200) {
            let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let what = name.split('-').next().unwrap_or("").to_owned();
            let about = match what.as_str() {
                "run" => "A title's run: its switches and VIbe's output.",
                "build" | "release" | "diag" => "A build's output.",
                "warm" => "A shader warm-up.",
                _ => "A job's output.",
            };
            out.push(Item { kind: Kind::Logs, name, about: about.into(), path: p, bytes, file: true });
        }
    }
    out
}
