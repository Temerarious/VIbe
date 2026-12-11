//! The setup, shown on the first start in place of the launcher: where the
//! launcher is installed, where its VIbe folder (with an empty Vibe-Data in
//! it) goes, and whether to include VIbe's build (the VIbe source folder
//! found on this PC, or VIbe's source downloaded into the VIbe folder and
//! built). Install copies the launcher's program there, adds a Start menu
//! shortcut, makes the folders, and starts the download and build if asked.

use std::path::{Path, PathBuf};

use eframe::egui;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Choose,
    Done,
}

/// How VIbe's build comes in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum VibeBuild {
    /// The VIbe source folder already on this PC.
    Found,
    /// VIbe's source downloaded into the VIbe folder, then built.
    Download,
    /// Not now: the VIbe source folder can be chosen later (Settings, Paths).
    Later,
}

pub(super) struct Setup {
    step: Step,
    install: String,
    home: String,
    build: VibeBuild,
    found: Option<PathBuf>,
    shortcut: bool,
    said: Vec<String>,
}

impl Setup {
    pub(super) fn new(s: &Settings) -> Setup {
        let found = s.root();
        Setup {
            step: Step::Welcome,
            install: settings::default_install_dir().map(|p| p.display().to_string()).unwrap_or_default(),
            home: s.home.clone().or_else(settings::default_home).map(|p| p.display().to_string()).unwrap_or_default(),
            build: if found.is_some() { VibeBuild::Found } else { VibeBuild::Download },
            found,
            shortcut: true,
            said: Vec::new(),
        }
    }
}

impl App {
    pub(super) fn setup_page(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        crate::theme::apply(ctx, t);
        let bg = ctx.layer_painter(egui::LayerId::background());
        crate::theme::paint_background(&bg, ctx.screen_rect(), self.s.theme, ctx.input(|i| i.time));
        ctx.request_repaint_after(Duration::from_millis(50));
        if self.mark.is_none() {
            let ppp = ctx.pixels_per_point();
            let c = crate::art::brand(104.0 * ppp);
            let image = egui::ColorImage::from_rgba_premultiplied([c.w, c.h], &c.premultiplied_rgba8());
            self.mark = Some((ppp, ctx.load_texture("mark", image, egui::TextureOptions::LINEAR)));
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
            let full = ui.max_rect();
            let w = (full.width() * 0.6).clamp(560.0, 780.0);
            let panel = egui::Rect::from_center_size(full.center(), egui::vec2(w, (full.height() * 0.86).min(640.0)));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(panel));
            egui::Frame::new().fill(t.panel).corner_radius(24.0).inner_margin(32.0).show(&mut child, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(panel.height() - 64.0);
                ui.vertical_centered(|ui| {
                    if let Some((_, mark)) = &self.mark {
                        let h = 96.0;
                        let size = egui::vec2(h * mark.size()[0] as f32 / mark.size()[1] as f32, h);
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(mark.id(), size)));
                    }
                });
                ui.add_space(8.0);
                let step = self.setup.as_ref().map_or(Step::Done, |s| s.step);
                match step {
                    Step::Welcome => self.setup_welcome(ui),
                    Step::Choose => self.setup_choose(ui),
                    Step::Done => self.setup_done(ui),
                }
            });
        });
    }

    fn setup_welcome(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("Welcome to the VIbe Launcher").size(30.0).strong().color(t.text));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(
                "A few choices first: where the launcher is installed, where your VIbe folder goes, and whether to include VIbe's build.",
            ).size(16.0).color(t.weak));
            ui.add_space(30.0);
            let go = action(ui, t, Some(Icon::Play), "Set up", egui::vec2(220.0, 52.0), t.accent);
            if !ui.memory(|m| m.focused().is_some()) {
                go.request_focus();
            }
            if go.clicked()
                && let Some(s) = &mut self.setup
            {
                s.step = Step::Choose;
            }
            ui.add_space(10.0);
            if ui.link(egui::RichText::new("Skip, and set things up later in Settings").color(t.weak)).clicked() {
                self.s.installed = true;
                self.setup = None;
                self.changed();
            }
        });
    }

    fn setup_choose(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        let Some(mut s) = self.setup.take() else { return };
        ui.label(egui::RichText::new("Install").size(26.0).strong().color(t.text));
        ui.add_space(8.0);
        let pick = |ui: &mut egui::Ui, name: &str, about: &str, value: &mut String| {
            ui.label(egui::RichText::new(name).size(16.0).strong().color(t.text));
            ui.label(egui::RichText::new(about).color(t.weak));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width() - 120.0));
                if action(ui, t, Some(Icon::Folder), "Browse", egui::vec2(110.0, 32.0), t.panel_hi).clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    *value = p.display().to_string();
                }
            });
            ui.add_space(10.0);
        };
        pick(ui, "Install location", "Where the launcher's program goes.", &mut s.install);
        pick(ui, "Your VIbe folder", "Vibe-Data goes inside it, with empty folders for games, shaders, saves, builds, mods, downloads and logs.", &mut s.home);
        ui.label(egui::RichText::new("VIbe's build").size(16.0).strong().color(t.text));
        let found_text = s.found.as_ref().map(|f| format!("Use the VIbe build at {}", f.display()));
        ui.horizontal_wrapped(|ui| {
            if let Some(text) = &found_text
                && ui.radio(s.build == VibeBuild::Found, text.as_str()).clicked()
            {
                s.build = VibeBuild::Found;
            }
        });
        if ui.radio(s.build == VibeBuild::Download, "Include VIbe's build: download its source into the VIbe folder and build it (needs Git and Rust)").clicked() {
            s.build = VibeBuild::Download;
        }
        if ui.radio(s.build == VibeBuild::Later, "Not now (choose the VIbe source folder later in Settings, Paths)").clicked() {
            s.build = VibeBuild::Later;
        }
        if s.build == VibeBuild::Download {
            let have = |p: &Option<(PathBuf, String)>| p.is_some();
            let missing: Vec<&str> = match &self.programs {
                Some(p) => [("Git", have(&p.git)), ("Rust", have(&p.cargo))].into_iter().filter(|(_, h)| !h).map(|(n, _)| n).collect(),
                None => Vec::new(),
            };
            if !missing.is_empty() {
                ui.label(egui::RichText::new(format!("Not found on this PC: {}. Install them first (the Download Manager links them), or choose Not now.", missing.join(" and "))).color(WARN));
            }
        }
        ui.add_space(6.0);
        toggle(ui, &mut s.shortcut, "Add a Start menu shortcut");
        ui.add_space(18.0);
        let mut install = false;
        let mut back = false;
        ui.horizontal(|ui| {
            ui.add_space(((ui.available_width() - 360.0) / 2.0).max(0.0));
            back = action(ui, t, Some(Icon::Back), "Back", egui::vec2(150.0, 48.0), t.panel_hi).clicked();
            install = action_enabled(ui, t, Some(Icon::Download), "Install", egui::vec2(190.0, 48.0), t.good, !s.install.trim().is_empty() && !s.home.trim().is_empty()).clicked();
        });
        if back {
            s.step = Step::Welcome;
        }
        if install {
            s.said = self.install(&s);
            s.step = Step::Done;
        }
        self.setup = Some(s);
    }

    /// Does what the setup's choices say, and says what came of each.
    fn install(&mut self, s: &Setup) -> Vec<String> {
        let mut said = Vec::new();
        let home = PathBuf::from(s.home.trim());
        let install = PathBuf::from(s.install.trim());
        // The VIbe folder and its Vibe-Data.
        if self.make_data_tree(&home.join("Vibe-Data")) {
            self.s.home = Some(home.clone());
            said.push(format!("Your VIbe folder is {}, with an empty Vibe-Data in it.", home.display()));
        } else {
            said.push(self.message.clone());
        }
        // The launcher's program.
        let exe = std::env::current_exe().ok();
        match exe.as_ref().map(|e| copy_self(e, &install)) {
            Some(Ok(to)) => {
                said.push(format!("The launcher is installed at {}.", to.display()));
                self.s.install_dir = Some(install.clone());
                if s.shortcut {
                    said.push(match shortcut(&to) {
                        Ok(()) => "A Start menu shortcut was added.".into(),
                        Err(e) => format!("No Start menu shortcut: {e}."),
                    });
                }
            }
            Some(Err(e)) => said.push(format!("The launcher was not copied: {e}.")),
            None => {}
        }
        // VIbe's build.
        match s.build {
            VibeBuild::Found => {
                if let Some(root) = &s.found {
                    self.s.repo_root = Some(root.clone());
                    let _ = std::fs::write(install.join("VIbe-root.txt"), root.display().to_string());
                    said.push(format!("VIbe's build is the one at {}.", root.display()));
                }
            }
            VibeBuild::Download => {
                let dir = home.join("VIbe");
                let git = self.git();
                let mut steps = vec![(
                    format!("git clone {} VIbe", update::REPOSITORY),
                    Work::Program { program: git, args: vec!["clone".into(), format!("{}.git", update::REPOSITORY), "VIbe".into()], log: "vibe-fetch".into(), alone: true },
                )];
                steps.push(("Release build".into(), Work::Program {
                    program: "cargo".into(),
                    args: ["build", "--release", "--locked", "-p", "VIbe", "--manifest-path"].map(str::to_owned).into_iter().chain(std::iter::once(dir.join("Cargo.toml").display().to_string())).collect(),
                    log: "vibe-build".into(),
                    alone: true,
                }));
                self.start(Plan { title: "VIbe: download and build".into(), root: home.clone(), steps, capture_dir: None });
                self.s.repo_root = Some(dir.clone());
                let _ = std::fs::write(install.join("VIbe-root.txt"), dir.display().to_string());
                said.push(format!("VIbe's source is downloading into {} and will be built: the activity dock shows it.", dir.display()));
            }
            VibeBuild::Later => said.push("VIbe's build can be chosen later (Settings, Paths).".into()),
        }
        self.s.installed = true;
        self.changed();
        said
    }

    fn setup_done(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("All set").size(30.0).strong().color(t.text));
        });
        ui.add_space(10.0);
        if let Some(s) = &self.setup {
            for line in &s.said {
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Check, t.good);
                    ui.label(egui::RichText::new(line).color(t.text));
                });
            }
        }
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            let go = action(ui, t, Some(Icon::Play), "Open the launcher", egui::vec2(260.0, 52.0), t.accent);
            if !ui.memory(|m| m.focused().is_some()) {
                go.request_focus();
            }
            if go.clicked() {
                self.setup = None;
                self.s.rescan();
                self.selected = self.visible().first().copied();
                self.translator = self.s.root().map(|r| switches::translator_switches(&r));
            }
        });
    }
}

/// Copies the launcher's program (and its icon, if beside it) into `dir`;
/// the program's path there. A copy already there is replaced.
fn copy_self(exe: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let to = dir.join(exe.file_name().unwrap_or_default());
    if to == exe {
        return Ok(to);
    }
    std::fs::copy(exe, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

/// A Start menu shortcut to `exe`, made with Windows' own scripting host.
fn shortcut(exe: &Path) -> Result<(), String> {
    let start = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Microsoft").join("Windows").join("Start Menu").join("Programs")).ok_or("no Start menu folder")?;
    let link = start.join("VIbe Launcher.lnk");
    let quote = |p: &Path| p.display().to_string().replace('\'', "''");
    let script = format!(
        "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.Save()",
        quote(&link),
        quote(exe),
        quote(exe.parent().unwrap_or(exe))
    );
    let mut c = std::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    super::title::hide_window(&mut c);
    match c.status() {
        Ok(st) if st.success() => Ok(()),
        Ok(st) => Err(format!("PowerShell ended with {st}")),
        Err(e) => Err(e.to_string()),
    }
}
