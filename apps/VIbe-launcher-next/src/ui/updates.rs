//! Updates, for the launcher and the compatibility layer apart (`crate::release`):
//! looked for as the launcher starts, beside the news, and offered in a
//! band at the top of the window; shown and taken in Settings, Updates.
//!
//! * The launcher updates from its own repository's releases, or from its
//!   source when the repository has commits newer than the build it is.
//! * The layer updates from VIbe's repository: through git (pull, then a
//!   release build) when the VIbe folder is a clone, else from its releases
//!   or its source the same way.
//!
//! An update from source is one click: the commit's source is downloaded as
//! an archive, built with the PC's Rust, and put in place.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;

use super::*;
use crate::release::{self, Lookup, Part, Release, SourceLook, Version};
use crate::theme::Theme;

/// What a look at a part's latest release brought back.
type Answer = Result<Option<Release>, String>;
/// What a look at a part's source brought back.
type SourceAnswer = Result<SourceLook, String>;

/// What an update under way says, then how it ended: for the launcher, the
/// new program to start.
enum Step {
    Say(String),
    Done(Result<Option<PathBuf>, String>),
}

#[derive(Default)]
pub(super) struct UpdateState {
    /// What the last look at each part's latest release found (the layer's
    /// only when its folder is not a clone).
    launcher: Option<Lookup>,
    layer: Option<Lookup>,
    asking: Vec<(Part, Receiver<Answer>)>,
    /// What the last look at each part's source found, and the looks under way.
    launcher_src: Option<SourceAnswer>,
    layer_src: Option<SourceAnswer>,
    asking_src: Vec<(Part, Receiver<SourceAnswer>)>,
    /// An update under way, and its last words.
    work: Option<(Part, Receiver<Step>)>,
    said: Option<(Part, String)>,
    /// The band offering updates was answered.
    offer_closed: bool,
}

impl App {
    /// Whether the VIbe folder is a clone made with git (it then updates
    /// through git, not from releases).
    fn layer_is_clone(&self) -> bool {
        self.s.root().is_some_and(|r| r.join(".git").exists())
    }

    /// Looks for both parts' updates on threads of their own (at start, as the
    /// news is read; or when asked). `asked`: the user asked, so git may ask
    /// for a sign-in.
    pub(super) fn check_updates(&mut self, ctx: &egui::Context, asked: bool) {
        let mut parts = vec![Part::Launcher];
        if self.s.root().is_some() && !self.layer_is_clone() {
            parts.push(Part::Layer);
        }
        for part in parts {
            if self.updates.asking.iter().any(|(p, _)| *p == part) {
                continue;
            }
            let (tx, rx) = channel();
            let ctx1 = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(release::latest(part));
                ctx1.request_repaint();
            });
            self.updates.asking.push((part, rx));
            if self.updates.asking_src.iter().any(|(p, _)| *p == part) {
                continue;
            }
            let base = match part {
                Part::Launcher => Some(release::LAUNCHER_COMMIT.to_owned()).filter(|c| !c.is_empty()),
                Part::Layer => self.s.root().and_then(|r| release::layer_commit(&r)),
            };
            let (tx, rx) = channel();
            let ctx1 = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(release::source_look(part, base.as_deref()));
                ctx1.request_repaint();
            });
            self.updates.asking_src.push((part, rx));
        }
        if asked {
            self.updates.offer_closed = false;
        }
        // The layer's clone, and the programs VIbe needs, through git.
        self.look(ctx, self.layer_is_clone(), asked);
    }

    /// Takes in what the looks found, and what an update under way says.
    pub(super) fn updates_arrived(&mut self, ctx: &egui::Context) {
        let mut done = Vec::new();
        for (k, (part, rx)) in self.updates.asking.iter().enumerate() {
            match rx.try_recv() {
                Ok(r) => done.push((k, *part, Some(r))),
                Err(TryRecvError::Disconnected) => done.push((k, *part, None)),
                Err(TryRecvError::Empty) => {}
            }
        }
        for (k, part, r) in done.into_iter().rev() {
            self.updates.asking.remove(k);
            let Some(r) = r else { continue };
            let lookup = match r {
                Err(e) => Lookup::Failed(e),
                Ok(latest) => {
                    let have = match part {
                        Part::Launcher => Version::parse(release::LAUNCHER_VERSION),
                        Part::Layer => self.s.root().and_then(|r| release::layer_have(&r)),
                    };
                    Lookup::of(latest, have.as_ref())
                }
            };
            match part {
                Part::Launcher => self.updates.launcher = Some(lookup),
                Part::Layer => self.updates.layer = Some(lookup),
            }
        }
        let mut done_src = Vec::new();
        for (k, (part, rx)) in self.updates.asking_src.iter().enumerate() {
            match rx.try_recv() {
                Ok(r) => done_src.push((k, *part, Some(r))),
                Err(TryRecvError::Disconnected) => done_src.push((k, *part, None)),
                Err(TryRecvError::Empty) => {}
            }
        }
        for (k, part, r) in done_src.into_iter().rev() {
            self.updates.asking_src.remove(k);
            let Some(r) = r else { continue };
            match part {
                Part::Launcher => self.updates.launcher_src = Some(r),
                Part::Layer => self.updates.layer_src = Some(r),
            }
        }
        let Some((part, rx)) = &self.updates.work else { return };
        let part = *part;
        loop {
            match rx.try_recv() {
                Ok(Step::Say(s)) => self.updates.said = Some((part, s)),
                Ok(Step::Done(r)) => {
                    self.updates.work = None;
                    self.update_done(ctx, part, r);
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.updates.work = None;
                    self.updates.said = Some((part, "The update stopped without a word.".into()));
                    return;
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }

    fn update_done(&mut self, ctx: &egui::Context, part: Part, r: Result<Option<PathBuf>, String>) {
        match (part, r) {
            (_, Err(e)) => {
                self.updates.said = Some((part, format!("Not updated: {e}")));
                self.message = format!("The {} was not updated: {e}", part.label().to_lowercase());
            }
            (Part::Launcher, Ok(Some(exe))) => self.start_new_launcher(ctx, &exe),
            (_, Ok(_)) => {
                self.updates.said = Some((part, "Updated.".into()));
                self.message = format!("The {} was updated.", part.label().to_lowercase());
                self.check_updates(ctx, false);
            }
        }
    }

    /// Starts the launcher just put in place, once this one has closed.
    fn start_new_launcher(&mut self, ctx: &egui::Context, exe: &std::path::Path) {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("cmd.exe");
        c.raw_arg(format!("/s /c \"ping -n 3 127.0.0.1 >nul & start \"\" \"{}\"\"", exe.display()));
        if let Some(dir) = exe.parent() {
            c.current_dir(dir);
        }
        c.env_remove("VIbe_LAUNCHER_FORWARDED");
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
        if self.dirty {
            self.s.save();
            self.dirty = false;
        }
        match c.spawn() {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.message = format!("The new launcher is in place but could not be started ({e}): start it again."),
        }
    }

    /// Why a part cannot be updated now, if it cannot.
    fn update_blocked(&self, part: Part) -> Option<String> {
        if self.updates.work.is_some() {
            return Some("An update is under way.".into());
        }
        match part {
            Part::Launcher if release::built_from_sources() && self.updates.launcher.as_ref().and_then(Lookup::newer).is_some() => {
                Some("This launcher was built from its sources: update it from source (Settings, Updates), not from a release.".into())
            }
            Part::Launcher => None,
            Part::Layer if jobs::GAME.load(std::sync::atomic::Ordering::Relaxed) => Some("Close the game first.".into()),
            Part::Layer if self.jobs.iter().any(Job::busy) => Some("Wait for the jobs under way to end.".into()),
            Part::Layer if self.s.root().is_none() => Some("Choose the VIbe folder first (Settings, Paths).".into()),
            Part::Layer => None,
        }
    }

    fn source(&self, part: Part) -> Option<&SourceLook> {
        match part {
            Part::Launcher => self.updates.launcher_src.as_ref()?.as_ref().ok(),
            Part::Layer => self.updates.layer_src.as_ref()?.as_ref().ok(),
        }
    }

    /// Why a part cannot be updated from its source now, if it cannot.
    fn source_blocked(&self, part: Part) -> Option<String> {
        if self.updates.work.is_some() {
            return Some("An update is under way.".into());
        }
        if self.programs.as_ref().is_some_and(|p| p.cargo.is_none()) {
            return Some(format!("Building from source needs Rust: get it from {} (the Downloads tab lists it).", update::RUST_PAGE));
        }
        if self.programs.is_none() {
            return Some("Still looking for Rust on this PC.".into());
        }
        match part {
            Part::Launcher => None,
            Part::Layer if self.layer_is_clone() => Some("This VIbe folder is a git clone: it updates through git.".into()),
            Part::Layer => self.update_blocked(Part::Layer),
        }
    }

    /// Whether a part's update is to come from its source: no newer release,
    /// and newer commits.
    fn updates_from_source(&self, part: Part) -> bool {
        let release = match part {
            Part::Launcher => self.updates.launcher.as_ref(),
            Part::Layer => self.updates.layer.as_ref(),
        };
        let release_newer = release.and_then(Lookup::newer).is_some() && !(part == Part::Launcher && release::built_from_sources());
        !release_newer && self.source(part).and_then(SourceLook::ahead).is_some()
    }

    /// What is offered for a part, in a few words: none when it is up to date.
    fn offer(&self, part: Part) -> Option<String> {
        match part {
            Part::Launcher if self.updates_from_source(Part::Launcher) => {
                let n = self.source(Part::Launcher)?.ahead()?;
                Some(format!("Launcher: {n} new commit{} on GitHub, built from source", if n == 1 { "" } else { "s" }))
            }
            Part::Launcher => {
                let r = self.updates.launcher.as_ref()?.newer()?;
                if release::built_from_sources() {
                    return None;
                }
                Some(format!("Launcher {} (this is {})", r.version, release::LAUNCHER_VERSION))
            }
            Part::Layer if self.layer_is_clone() => match &self.check {
                Some(c @ Check::Known { behind, .. }) if c.can_update() => {
                    Some(format!("Compatibility layer: {behind} new commit{}", if *behind == 1 { "" } else { "s" }))
                }
                _ => None,
            },
            Part::Layer if self.updates_from_source(Part::Layer) => {
                let n = self.source(Part::Layer)?.ahead()?;
                Some(format!("Compatibility layer: {n} new commit{} on GitHub, built from source", if n == 1 { "" } else { "s" }))
            }
            Part::Layer => match self.updates.layer.as_ref()? {
                Lookup::Newer { latest, have } => Some(format!(
                    "Compatibility layer {} (this folder has {})",
                    latest.version,
                    have.as_ref().map_or("an unknown version".to_owned(), |v| v.to_string())
                )),
                _ => None,
            },
        }
    }

    /// Updates a part: the launcher from its release; the layer through git
    /// (a clone) or from its release.
    fn take(&mut self, ctx: &egui::Context, part: Part) {
        if self.updates_from_source(part) {
            self.take_source(ctx, part);
            return;
        }
        if let Some(why) = self.update_blocked(part) {
            self.message = why;
            return;
        }
        if part == Part::Layer && self.layer_is_clone() {
            if let Some(root) = self.s.root() {
                self.take_update(&root);
            }
            return;
        }
        let lookup = match part {
            Part::Launcher => &self.updates.launcher,
            Part::Layer => &self.updates.layer,
        };
        let Some(latest) = lookup.as_ref().and_then(Lookup::newer).cloned() else { return };
        let root = self.s.root();
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let say = |s: String| {
                let _ = tx.send(Step::Say(s));
                ctx2.request_repaint();
            };
            let r = release::fetch(&latest, part, &say).and_then(|file| match part {
                Part::Launcher => {
                    say("Putting the new launcher in place".into());
                    release::put_launcher(&file).map(Some)
                }
                Part::Layer => {
                    let root = root.ok_or("no VIbe folder")?;
                    release::put_layer(&file, &root, &latest.version, &say).map(|()| None)
                }
            });
            let _ = tx.send(Step::Done(r));
            ctx2.request_repaint();
        });
        self.updates.said = Some((part, "Starting".into()));
        self.updates.work = Some((part, rx));
        self.updates.offer_closed = true;
    }

    /// Updates a part from its source's newest commit: downloaded, built with
    /// the PC's Rust, and put in place; one job, its steps said as it goes.
    fn take_source(&mut self, ctx: &egui::Context, part: Part) {
        if let Some(why) = self.source_blocked(part) {
            self.message = why;
            return;
        }
        let Some(head) = self.source(part).map(|s| s.head().clone()) else {
            self.message = "The source has not been looked at yet: Check for updates first.".into();
            return;
        };
        let Some(cargo) = self.programs.as_ref().and_then(|p| p.cargo.as_ref()).map(|(c, _)| c.clone()) else { return };
        let root = self.s.root();
        let starting = format!("Starting: commit {} ({})", head.short(), head.title);
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let say = |s: String| {
                let _ = tx.send(Step::Say(s));
                ctx2.request_repaint();
            };
            let r = release::fetch_source(part, &head.sha, &say).and_then(|source| match part {
                Part::Launcher => {
                    let exe = release::build_launcher_source(&cargo, &source, &head.sha, &say)?;
                    say("Putting the new launcher in place".into());
                    release::put_launcher(&exe).map(Some)
                }
                Part::Layer => {
                    let root = root.ok_or("no VIbe folder")?;
                    release::put_layer_source(&cargo, &source, &root, &head.sha, &say).map(|()| None)
                }
            });
            let _ = tx.send(Step::Done(r));
            ctx2.request_repaint();
        });
        self.updates.said = Some((part, starting));
        self.updates.work = Some((part, rx));
        self.updates.offer_closed = true;
    }

    /// A part's source: the newest commit, what is new since this build, and
    /// the button that builds it. The part to update, if pressed.
    fn source_rows(&self, ui: &mut egui::Ui, t: &Theme, part: Part) -> Option<Part> {
        let answer = match part {
            Part::Launcher => self.updates.launcher_src.as_ref(),
            Part::Layer => self.updates.layer_src.as_ref(),
        };
        ui.add_space(6.0);
        ui.label(egui::RichText::new("From source").strong().color(t.text));
        let look = match answer {
            None => {
                ui.label(egui::RichText::new("Not looked at yet.").color(t.weak));
                return None;
            }
            Some(Err(e)) => {
                ui.label(egui::RichText::new(format!("Could not look: {e}")).color(WARN));
                return None;
            }
            Some(Ok(look)) => look,
        };
        let head = look.head();
        let (text, color, label) = match look {
            SourceLook::Same { .. } => (format!("Up to date with the newest commit, {} ({}).", head.short(), head.title), t.good, None),
            SourceLook::Ahead { news, .. } => (
                format!("{} new commit{} since this build; the newest is {} ({}).", news.len(), if news.len() == 1 { "" } else { "s" }, head.short(), head.title),
                t.text,
                Some("Update from source"),
            ),
            SourceLook::Unknown { .. } => (
                format!("The commit this was built from is not known. The newest is {} ({}).", head.short(), head.title),
                t.weak,
                Some("Build the newest source"),
            ),
        };
        ui.label(egui::RichText::new(text).color(color));
        let mut pressed = None;
        if let Some(label) = label {
            let blocked = self.source_blocked(part);
            let r = action_enabled(ui, t, Some(Icon::Download), label, egui::vec2(240.0, 38.0), if look.ahead().is_some() { t.good } else { t.panel_hi }, blocked.is_none());
            let r = match &blocked {
                Some(why) => r.on_disabled_hover_text(why),
                None => r.on_hover_text(format!(
                    "Downloads commit {} from {} over https, builds it with this PC's Rust ({}), and puts it in place. GitHub gives no SHA-256 for a source archive: the commit is what you get.",
                    head.short(),
                    part.repository(),
                    match part {
                        Part::Launcher => "cargo build --release --locked",
                        Part::Layer => "cargo build --release --locked -p VIbe",
                    }
                )),
            };
            if r.clicked() {
                pressed = Some(part);
            }
        }
        if let SourceLook::Ahead { news, .. } = look
            && !news.is_empty()
        {
            egui::CollapsingHeader::new(egui::RichText::new(format!("New commits ({})", news.len())).color(t.text)).id_salt(("src-commits", part.label())).show(ui, |ui| {
                for c in news.iter().take(30) {
                    ui.label(egui::RichText::new(format!("{} {}", c.short(), c.title)).monospace().small().color(t.weak));
                }
            });
        }
        pressed
    }

    /// The band across the top of the window offering what the looks at
    /// start found; it goes once answered.
    pub(super) fn update_offer(&mut self, ui: &mut egui::Ui) {
        if self.updates.offer_closed || self.setup.is_some() {
            return;
        }
        let offers: Vec<(Part, String)> = [Part::Launcher, Part::Layer].into_iter().filter_map(|p| self.offer(p).map(|o| (p, o))).collect();
        if offers.is_empty() {
            return;
        }
        let t = self.theme();
        let mut take = None;
        let mut later = false;
        let mut details = false;
        egui::Frame::new().fill(t.accent.gamma_multiply(0.22)).stroke(egui::Stroke::new(1.0_f32, t.accent)).corner_radius(14.0).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                crate::icons::paint(ui.painter(), r, Icon::Download, t.text);
                ui.label(egui::RichText::new(if offers.len() == 1 { "An update is ready:" } else { "Updates are ready:" }).strong().color(t.text));
                for (part, text) in &offers {
                    ui.label(egui::RichText::new(text).color(t.text));
                    let blocked = self.update_blocked(*part);
                    let label = match part {
                        Part::Launcher => "Update the launcher",
                        Part::Layer => "Update the layer",
                    };
                    let r = action_enabled(ui, t, None, label, egui::vec2(190.0, 32.0), t.good, blocked.is_none());
                    let r = match &blocked {
                        Some(why) => r.on_disabled_hover_text(why),
                        None => r,
                    };
                    if r.clicked() {
                        take = Some(*part);
                    }
                    ui.add_space(8.0);
                }
                details = action(ui, t, None, "Details", egui::vec2(110.0, 32.0), t.panel_hi).clicked();
                later = action(ui, t, None, "Later", egui::vec2(100.0, 32.0), t.panel_hi).clicked();
            });
        });
        ui.add_space(8.0);
        if let Some(p) = take {
            self.take(ui.ctx(), p);
        }
        if details {
            self.tab = Tab::Settings;
            self.settings_tab = SettingsTab::Updates;
        }
        if later {
            self.updates.offer_closed = true;
        }
    }

    /// Settings, Updates: each part, what it has, the latest release, and its
    /// own Update button.
    pub(super) fn updates_page(&mut self, ui: &mut egui::Ui) {
        let t = self.theme();
        heading(
            ui,
            t,
            "Updates",
            "The launcher and the compatibility layer update apart: either can be updated without the other. A release's download \
             is checked against the SHA-256 it lists before it is used; newer commits than the last release are built from their \
             source with this PC's Rust, in one click.",
        );
        ui.add_space(6.0);
        let mut take = None;
        let mut take_src = None;
        let mut check = false;
        // The launcher.
        card(t).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Launcher").size(18.0).strong().color(t.text));
                badge(ui, &format!("This is {}", release::LAUNCHER_VERSION), t.panel_hi);
                if release::built_from_sources() {
                    badge(ui, "Built from sources", t.panel_hi);
                }
            });
            ui.label(egui::RichText::new(format!("From {}'s releases.", Part::Launcher.repository())).color(t.weak));
            take = take.or(self.part_rows(ui, t, Part::Launcher, self.updates.launcher.clone()));
            if let Some(p) = self.source_rows(ui, t, Part::Launcher) {
                take_src = Some(p);
            }
        });
        ui.add_space(10.0);
        // The layer.
        card(t).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Compatibility layer").size(18.0).strong().color(t.text));
                match self.s.root() {
                    Some(r) if self.layer_is_clone() => {
                        badge(ui, "Git clone", t.panel_hi);
                        ui.label(egui::RichText::new(r.display().to_string()).monospace().small().color(t.weak));
                    }
                    Some(r) => {
                        let have = release::layer_have(&r).map_or("version unknown".to_owned(), |v| format!("This folder has {v}"));
                        badge(ui, &have, t.panel_hi);
                    }
                    None => {
                        badge(ui, "No VIbe folder chosen", WARN);
                    }
                }
            });
            if self.layer_is_clone() {
                ui.label(
                    egui::RichText::new("This VIbe folder is a git clone: it updates through git (pull, then the release build).").color(t.weak),
                );
                if let Some(c) = &self.check {
                    ui.label(egui::RichText::new(c.summary()).color(t.text));
                }
                let blocked = self.update_blocked(Part::Layer);
                let can = self.check.as_ref().is_some_and(Check::can_update) && self.updating.is_none() && blocked.is_none();
                let r = action_enabled(ui, t, Some(Icon::Download), "Update the layer", egui::vec2(200.0, 38.0), t.good, can);
                if r.on_hover_text("git pull --ff-only, then the release build.").clicked() {
                    take = Some(Part::Layer);
                }
                if let Some(Check::Known { news, .. }) = &self.check
                    && !news.is_empty()
                {
                    egui::CollapsingHeader::new(egui::RichText::new(format!("New commits ({})", news.len())).color(t.text)).id_salt("upd-commits").show(ui, |ui| {
                        for line in news {
                            ui.label(egui::RichText::new(line).monospace().small().color(t.weak));
                        }
                    });
                }
            } else {
                ui.label(egui::RichText::new(format!("From {}'s releases.", Part::Layer.repository())).color(t.weak));
                take = take.or(self.part_rows(ui, t, Part::Layer, self.updates.layer.clone()));
                if let Some(p) = self.source_rows(ui, t, Part::Layer) {
                    take_src = Some(p);
                }
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let looking = !self.updates.asking.is_empty() || !self.updates.asking_src.is_empty() || self.looking.is_some();
            check = action_enabled(ui, t, Some(Icon::Refresh), "Check for updates", egui::vec2(200.0, 38.0), t.panel_hi, !looking).clicked();
            if looking {
                ui.spinner();
            }
            let mut on = !self.s.no_update_check;
            if toggle(ui, &mut on, "Check for updates when the launcher starts").changed() {
                self.s.no_update_check = !on;
                self.changed();
            }
        });
        if let Some(p) = take {
            self.take(ui.ctx(), p);
        }
        if let Some(p) = take_src {
            self.take_source(ui.ctx(), p);
        }
        if check {
            self.check_updates(ui.ctx(), true);
        }
    }

    /// A part's latest release, its notes, its Update button and what an
    /// update of it says: the part to update, if its button was pressed.
    fn part_rows(&self, ui: &mut egui::Ui, t: &Theme, part: Part, lookup: Option<Lookup>) -> Option<Part> {
        let mut pressed = None;
        match &lookup {
            None => {
                ui.label(egui::RichText::new("Not looked at yet.").color(t.weak));
            }
            Some(Lookup::NoRelease) => {
                ui.label(egui::RichText::new("No release has been published yet.").color(t.weak));
            }
            Some(Lookup::Failed(e)) => {
                ui.label(egui::RichText::new(format!("Could not look: {e}")).color(WARN));
            }
            Some(Lookup::UpToDate { latest }) => {
                ui.label(egui::RichText::new(format!("Up to date: {} is the latest release.", latest.version)).color(t.good));
            }
            Some(Lookup::Newer { latest, .. }) => {
                ui.label(egui::RichText::new(format!("{} is out{}.", latest.name, published(&latest.published))).strong().color(t.text));
                let file = latest.file_for(part);
                let checked = file.is_some_and(|f| f.sha256.is_some()) || latest.sums().is_some();
                ui.horizontal_wrapped(|ui| {
                    let blocked = self.update_blocked(part).or_else(|| match (file, checked) {
                        (None, _) => Some(format!("The release has no {} file: see its page.", part.label().to_lowercase())),
                        (_, false) => Some("The release lists no SHA-256 for its file, so it is not used: see its page.".into()),
                        _ => None,
                    });
                    let label = match part {
                        Part::Launcher => "Update the launcher",
                        Part::Layer => "Update the layer",
                    };
                    let r = action_enabled(ui, t, Some(Icon::Download), label, egui::vec2(220.0, 38.0), t.good, blocked.is_none());
                    let r = match &blocked {
                        Some(why) => r.on_disabled_hover_text(why),
                        None => r.on_hover_text(file.map_or(String::new(), |f| format!("{} ({:.1} MB), checked against its SHA-256", f.name, f.size as f64 / 1e6))),
                    };
                    if r.clicked() {
                        pressed = Some(part);
                    }
                    if !latest.page.is_empty() && ui.link("Release page").clicked() {
                        open_page(&latest.page);
                    }
                });
                if !latest.notes.is_empty() {
                    egui::CollapsingHeader::new(egui::RichText::new("What is new").color(t.text)).id_salt(("upd-notes", part.label())).show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&latest.notes).color(t.weak)).wrap());
                    });
                }
            }
        }
        if let Some((p, said)) = &self.updates.said
            && *p == part
        {
            ui.horizontal(|ui| {
                if self.updates.work.as_ref().is_some_and(|(w, _)| *w == part) {
                    ui.spinner();
                }
                ui.label(egui::RichText::new(said).color(t.text));
            });
        }
        pressed
    }
}

/// `, published 10 Dec 2026` from GitHub's time.
fn published(at: &str) -> String {
    crate::news::iso_time(at).map_or(String::new(), |s| {
        let full = crate::news::show_time(s);
        format!(", published {}", full.split(',').next().unwrap_or(&full))
    })
}
