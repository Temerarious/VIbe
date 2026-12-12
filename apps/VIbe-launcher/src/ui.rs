//! The launcher's window: a deep red bar with the obsidian VIbe mark and
//! four tabs (Library, Controls, Builds, Settings). The Library shows the jobs' progress pinned
//! at its top and the titles beneath; each title's gear opens its run
//! options, the shared run options and its details.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::jobs::{self, Job, Kind, Learned, Plan, Status, Work};
use crate::builds;
use crate::mods;
use crate::profiles::{self, MouseTo, Profile};
use crate::settings::{
    self, Base, Build, Console, DlssMode, DlssPreset, LaunchOptions, Picture, Quality, Settings, WarmWhen, WindowMode, largest_program,
    programs,
};
use crate::switches;
use crate::update::{self, Check};

/// The title of the job that downloads NVIDIA's files.
const NVIDIA_JOB: &str = "NVIDIA files";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Library,
    Controls,
    Builds,
    Settings,
}

/// The tabs of a title's settings window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TitleTab {
    /// This title's run options (or that it uses the shared ones).
    Run,
    /// The run options every title without its own uses.
    Shared,
    /// Name, cover, program, scripted presses, notes.
    Details,
}

/// The deep red of the top bar.
pub const BAR_RED: egui::Color32 = egui::Color32::from_rgb(92, 10, 20);
/// Behind the top bar's scene ([`crate::banner`]), until it is painted.
const BAR_NIGHT: egui::Color32 = egui::Color32::from_rgb(14, 7, 22);
/// The sky the scene shows above the logo and the tabs, in points.
const SKY_ROOM: f32 = 46.0;
const GREEN: egui::Color32 = egui::Color32::from_rgb(40, 150, 64);
const RED: egui::Color32 = egui::Color32::from_rgb(190, 52, 52);

/// The mark's height and the tabs', in points; each tab's cell is as wide
/// as the widest tab's lettering and this much more, so they sit evenly.
const MARK_H: f32 = 58.0;
const TAB_H: f32 = 30.0;
const TAB_ROOM: f32 = 44.0;

/// The obsidian-glass lettering of the bar (`crate::art` draws it), drawn
/// for the screen's own pixel size so it stays sharp.
struct Art {
    ppp: f32,
    mark: egui::TextureHandle,
    library: egui::TextureHandle,
    controls: egui::TextureHandle,
    builds: egui::TextureHandle,
    settings: egui::TextureHandle,
    underline: egui::TextureHandle,
}

impl Art {
    fn draw(ctx: &egui::Context) -> Art {
        let ppp = ctx.pixels_per_point();
        let tex = |name: &str, c: crate::art::Canvas| {
            let image = egui::ColorImage::from_rgba_premultiplied([c.w, c.h], &c.premultiplied_rgba8());
            ctx.load_texture(name, image, egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)))
        };
        // The letters a little smaller than the box, for the margin the glow has.
        Art {
            ppp,
            mark: tex("mark", crate::art::brand(MARK_H * ppp)),
            library: tex("tab-library", crate::art::word("Library", TAB_H * ppp * 0.9)),
            controls: tex("tab-controls", crate::art::word("Controls", TAB_H * ppp * 0.9)),
            builds: tex("tab-builds", crate::art::word("Builds", TAB_H * ppp * 0.9)),
            settings: tex("tab-settings", crate::art::word("Settings", TAB_H * ppp * 0.9)),
            underline: tex("underline", crate::art::underline(8.0 * ppp)),
        }
    }
}

pub struct App {
    s: Settings,
    tab: Tab,
    selected: Option<usize>,
    jobs: Vec<Job>,
    learned_tx: Sender<Learned>,
    learned_rx: Receiver<Learned>,
    covers: HashMap<PathBuf, Option<egui::TextureHandle>>,
    /// The job whose output is shown.
    output: Option<usize>,
    /// The title whose settings window is open.
    editing: Option<usize>,
    dirty: bool,
    saved: Instant,
    message: String,
    /// The switch names the translator reads (its cache key), found in its source.
    translator: Option<BTreeSet<String>>,
    art: Option<Art>,
    title_tab: TitleTab,
    /// The start of the game the start-up mark was last shown for.
    splashed: Option<Instant>,
    /// The programs VIbe needs but does not ship, once looked for.
    programs: Option<update::Programs>,
    /// What the last look at the repository found.
    check: Option<Check>,
    /// A look under way (`crate::update`), and whether it is a quiet one
    /// (at start: it only tells of an update).
    looking: Option<(Receiver<update::Found>, bool)>,
    /// The update job, until it ends.
    updating: Option<Job>,
    /// New commits were taken: the launcher is built anew when started again.
    updated: bool,
    /// Controls: the profiles, the one being edited, and what came of the last save.
    profiles: Vec<Profile>,
    profile_at: Option<usize>,
    /// Controls: the built-in layout shown (locked), if one is, in place of a profile.
    default_at: Option<usize>,
    /// Mods: the title whose mod manager is open, and the manager's state.
    mods_of: Option<usize>,
    mods: crate::mods::Manager,
    /// The top bar's scene, painted for this screen's scale.
    banner: Option<(f32, egui::TextureHandle)>,
    /// NVIDIA's shader heap, as the run options show it.
    heap: crate::heap::Heap,
    profile_note: String,
    /// The chosen profile's name when it was chosen or last saved: a Save
    /// under another name renames it in the run options that chose it.
    profile_was: String,
    /// The Builds tab.
    outside: Outside,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        let mut s = Settings::load();
        s.rescan();
        let (learned_tx, learned_rx) = channel();
        let mut app = App {
            s,
            tab: Tab::Library,
            selected: None,
            jobs: Vec::new(),
            learned_tx,
            learned_rx,
            covers: HashMap::new(),
            output: None,
            editing: None,
            dirty: false,
            saved: Instant::now(),
            message: String::new(),
            translator: None,
            art: None,
            title_tab: TitleTab::Run,
            splashed: None,
            programs: None,
            check: None,
            looking: None,
            updating: None,
            updated: false,
            profiles: profiles::load_all(),
            profile_at: None,
            default_at: None,
            mods_of: None,
            mods: crate::mods::Manager::default(),
            banner: None,
            heap: crate::heap::Heap::default(),
            profile_note: String::new(),
            profile_was: String::new(),
            outside: Outside::default(),
        };
        app.profile_at = (!app.profiles.is_empty()).then_some(0);
        app.profile_was = app.profiles.first().map(|p| p.name.clone()).unwrap_or_default();
        app.look(&cc.egui_ctx, !app.s.no_update_check, false);
        if app.s.root().is_none() {
            app.tab = Tab::Settings;
            app.message = "Choose the VIbe folder (the one with .VIbe-root and target\\ in it).".into();
        } else if app.s.library_dirs.is_empty() {
            app.tab = Tab::Settings;
            app.message = "Add a library folder: each folder in it that holds a title's program is a title.".into();
        }
        app.selected = app.visible().first().copied();
        app.translator = app.s.root().map(|r| switches::translator_switches(&r));
        // Groups of an earlier launcher that this one no longer has are let go.
        app.s.launch.groups.retain(|g| switches::GROUPS.iter().any(|x| x.id == g));
        for t in &mut app.s.titles {
            if let Some(o) = &mut t.run {
                o.groups.retain(|g| switches::GROUPS.iter().any(|x| x.id == g));
            }
        }
        app
    }

    fn visible(&self) -> Vec<usize> {
        (0..self.s.titles.len()).filter(|&i| !self.s.titles[i].hidden).collect()
    }

    fn changed(&mut self) {
        self.dirty = true;
    }

    fn cover(&mut self, ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
        if let Some(t) = self.covers.get(path) {
            return t.clone();
        }
        let tex = image::open(path).ok().map(|img| {
            let img = img.thumbnail(360, 360).to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            ctx.load_texture(path.display().to_string(), pixels, egui::TextureOptions::LINEAR)
        });
        self.covers.insert(path.to_path_buf(), tex.clone());
        tex
    }

    fn start(&mut self, plan: Plan) {
        self.jobs.push(jobs::start(plan, self.learned_tx.clone()));
    }

    fn learn(&mut self) {
        while let Ok(l) = self.learned_rx.try_recv() {
            match l {
                Learned::BuildUnits { key, units } => {
                    self.s.build_units.insert(key, units);
                }
                Learned::Warmed { folder, seconds, total, signature } => {
                    if let Some(t) = self.s.titles.iter_mut().find(|t| t.folder == folder) {
                        t.warm_seconds = Some(seconds);
                        t.warm_total = Some(total);
                        t.warm_signature = Some(signature);
                    }
                }
            }
            self.dirty = true;
        }
    }

    // ---- Downloads and updates ----

    /// Looks for the programs VIbe needs and, with `repo`, at the repository;
    /// `ask`: git may ask for a sign-in (a look the user asked for).
    fn look(&mut self, ctx: &egui::Context, repo: bool, ask: bool) {
        let ctx = ctx.clone();
        let repo = if repo { self.s.root().map(|r| (r, ask)) } else { None };
        self.looking = Some((update::look(repo, move || ctx.request_repaint()), !ask));
    }

    /// Takes what a look found, once it has.
    fn looked(&mut self) {
        let Some((rx, quiet)) = &self.looking else { return };
        let found = match rx.try_recv() {
            Ok(f) => f,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.looking = None;
                return;
            }
        };
        let quiet = *quiet;
        self.looking = None;
        self.programs = Some(found.programs);
        if let Some(c) = found.check {
            if quiet
                && self.message.is_empty()
                && let Check::Known { behind, .. } = &c
                && c.can_update()
            {
                self.message = format!(
                    "An update is ready: {behind} new commit{} in the repository (Settings, Updates).",
                    if *behind == 1 { "" } else { "s" }
                );
            }
            self.check = Some(c);
        }
    }

    /// Whether a job of this title waits or runs.
    fn running(&self, title: &str) -> bool {
        self.jobs.iter().any(|j| j.busy() && j.title() == title)
    }

    /// Downloads NVIDIA's files with `scripts\get-nvidia-sdks.ps1`: from
    /// NVIDIA's own GitHub into nvidia-sdk in the VIbe folder, where the run
    /// options look by default.
    fn download_nvidia(&mut self) {
        let Some(root) = self.s.root() else {
            self.message = "Choose the VIbe folder first: the download script is in it.".into();
            return;
        };
        if self.running(NVIDIA_JOB) {
            self.message = "NVIDIA's files are being downloaded already (the Library's Build & tools box).".into();
            return;
        }
        let script = root.join("scripts").join("get-nvidia-sdks.ps1");
        if !script.is_file() {
            self.message = format!("{} is missing.", script.display());
            return;
        }
        let mut args: Vec<String> = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"].map(str::to_owned).to_vec();
        args.push(script.display().to_string());
        let w = Work::Program { program: "powershell.exe".into(), args, log: "nvidia-files".into(), alone: false };
        let steps = vec![("Downloading NVIDIA's files (about 70 MB)".to_owned(), w)];
        self.start(Plan { title: NVIDIA_JOB.into(), root, steps, capture_dir: None });
        self.message = "Downloading NVIDIA's files from NVIDIA's GitHub: the Library's Build & tools box shows it.".into();
    }

    /// Takes the new commits (`git pull --ff-only`) and builds VIbe with them.
    fn take_update(&mut self, root: &Path) {
        let Some((git, _)) = self.programs.as_ref().and_then(|p| p.git.clone()) else {
            self.message = "Git was not found.".into();
            return;
        };
        let pull = Work::Program {
            program: git.display().to_string(),
            args: vec!["pull".into(), "--ff-only".into()],
            log: "update".into(),
            alone: true,
        };
        let steps = vec![("git pull --ff-only".to_owned(), pull), (Build::Release.label().to_owned(), self.build_work(Build::Release))];
        let job = jobs::start(Plan { title: "Update".into(), root: root.to_path_buf(), steps, capture_dir: None }, self.learned_tx.clone());
        self.updating = Some(job.clone());
        self.jobs.push(job);
        self.message = "Updating: the Library's Build & tools box shows it.".into();
    }

    /// Notes the end of the update job, and looks at the repository again.
    fn update_ended(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.updating else { return };
        let status = job.status();
        if matches!(status, Status::Running | Status::Waiting) {
            return;
        }
        // The first step is the pull: once it is done, the sources are new.
        let pulled = job.snapshot().1.first().is_some_and(|s| s.status == Status::Done);
        self.updating = None;
        self.updated |= pulled;
        self.message = match (status, pulled) {
            (Status::Done, _) => "Updated, and VIbe built anew. Restart the launcher (Settings, Updates) to build it anew too.".into(),
            (_, true) => "The new commits were taken, but VIbe's build did not finish: see its log.".into(),
            _ => "The update did not finish: see its log (the Library's Build & tools box).".into(),
        };
        self.look(ctx, true, false);
    }

    /// Closes the launcher and starts `VIbe-Launcher.cmd`, which builds the
    /// launcher anew and starts it (a running program cannot be built over).
    fn restart(&mut self, ctx: &egui::Context, root: &Path) {
        use std::os::windows::process::CommandExt;
        let script = root.join("VIbe-Launcher.cmd");
        if !script.is_file() {
            self.message = format!("{} is missing.", script.display());
            return;
        }
        let mut c = std::process::Command::new("cmd.exe");
        // A pause for this window to close first, in a console window of its own.
        c.raw_arg(format!("/s /c \"ping -n 4 127.0.0.1 >nul & call \"{}\"\"", script.display()));
        c.current_dir(root).env_remove("VIbe_LAUNCHER_FORWARDED");
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        c.creation_flags(CREATE_NEW_CONSOLE);
        match c.spawn() {
            Ok(_) => {
                if self.dirty {
                    self.s.save();
                    self.dirty = false;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.message = format!("{} could not be started: {e}", script.display()),
        }
    }

    // ---- What jobs are made of ----

    fn build_work(&self, build: Build) -> Work {
        Work::Build {
            key: build.key().to_owned(),
            args: build.cargo_args().into_iter().map(str::to_owned).collect(),
            units_before: self.s.build_units.get(build.key()).copied(),
        }
    }

    /// Paths every job about a title gets.
    fn path_env(&self, folder: &Path) -> Vec<(String, String)> {
        let mut v = vec![("VIbe_GAME_DIR".to_owned(), folder.display().to_string())];
        if let Some(c) = &self.s.cache_dir {
            v.push(("VIbe_CACHE_DIR".to_owned(), c.display().to_string()));
        }
        if let Some(d) = &self.s.data_dir {
            v.push(("VIbe_DATA_DIR".to_owned(), d.display().to_string()));
        }
        v
    }

    /// Paths for a job about no title.
    fn plain_env(&self) -> BTreeMap<String, String> {
        let mut v = BTreeMap::new();
        if let Some(c) = &self.s.cache_dir {
            v.insert("VIbe_CACHE_DIR".to_owned(), c.display().to_string());
        }
        if let Some(d) = &self.s.data_dir {
            v.insert("VIbe_DATA_DIR".to_owned(), d.display().to_string());
        }
        v
    }

    /// The program title `idx` starts: the one chosen, else the largest in
    /// its folder, as `VIbe play` picks it.
    fn program(&self, idx: usize) -> Result<PathBuf, String> {
        let t = &self.s.titles[idx];
        if let Some(p) = &t.exe {
            return if p.is_file() { Ok(p.clone()) } else { Err(format!("{} is gone: choose the program under Details", p.display())) };
        }
        largest_program(&t.folder).ok_or_else(|| "no program found in the title's folder".into())
    }

    /// Every switch a run of title `idx` gets: the base it starts from (the
    /// tested base or `VIbe play`'s table), the ticked groups, the run
    /// options as `VIbe play` and the base script turn them into
    /// switches, the scripted presses and captures, the custom lines and the
    /// title's paths. `for_warm`: without what only a played run needs. The
    /// folder its captures go to, if any (made when the run starts).
    fn run_env(&self, idx: usize, root: &Path, stamp: &str, for_warm: bool) -> (BTreeMap<String, String>, Option<PathBuf>) {
        let o = self.s.options_for(idx);
        let t = &self.s.titles[idx];
        let (nvidia, found) = switches::nvidia_dir(&o, Some(root));
        let mut extra: Vec<(String, String)> = Vec::new();
        let mut capture_dir = None;
        if !for_warm {
            if o.use_keys && !t.keys.trim().is_empty() {
                extra.push(("VIbe_KEYS".into(), t.keys.trim().to_owned()));
            }
            // The Controls profile these options chose, written out for VIbe to read;
            // one that moves a stick with the mouse also has VIbe take the mouse in
            // the game's window.
            // A built-in layout is written apart from one's own profiles.
            let defaults = Profile::defaults_with(self.s.mouse_sensitivity);
            let written = match defaults.iter().find(|p| p.name == o.input_profile) {
                Some(p) => profiles::save_default(p).ok().map(|path| (p, path)),
                None => self
                    .profiles
                    .iter()
                    .find(|p| !o.input_profile.is_empty() && p.name == o.input_profile)
                    .and_then(|p| profiles::save(p).ok().map(|path| (p, path))),
            };
            if let Some((p, path)) = written {
                extra.push(("VIbe_INPUT_PROFILE".into(), path.display().to_string()));
                if p.uses_mouse() {
                    extra.push(("VIbe_MOUSE_CAPTURE".into(), "1".into()));
                }
            }
            // The mods turned on for this title: VIbe loads the programs in
            // their folders before the title starts.
            if let Some(m) = self.s.mods.get(&t.folder.display().to_string()) {
                let dir = mods::folder(self.s.data_root.as_deref(), &t.name);
                let on: Vec<String> =
                    m.list.iter().filter(|m| m.enabled && !m.folder.is_empty()).map(|m| dir.join(&m.folder).display().to_string()).collect();
                if !on.is_empty() {
                    extra.push(("VIbe_MODS".into(), on.join(";")));
                }
            }
            if o.build == Build::Diag && o.capture {
                let dir = settings::runs_dir().join(format!("capture-{stamp}"));
                extra.push(("VIbe_CAPTURE".into(), dir.display().to_string()));
                if o.capture_world {
                    extra.push(("VIbe_CAPTURE_WORLD".into(), "1".into()));
                }
                if o.capture_targets {
                    extra.push(("VIbe_DUMP_TARGETS".into(), "1".into()));
                }
                capture_dir = Some(dir);
            }
        }
        let env = switches::merge(&[
            switches::base(root, o.base),
            switches::from_groups(&o),
            switches::from_options(&o, found.then_some(nvidia.as_path())),
            extra,
            switches::custom(&o.custom),
            self.path_env(&t.folder),
        ]);
        (env, capture_dir)
    }

    /// What the Controls profile box of the run options offers: the name a
    /// choice is kept by, and how it is shown. The two built-in layouts come
    /// first, then one's own profiles, each after its kind.
    fn profile_choices(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = Profile::defaults().iter().map(|p| (p.name.clone(), p.name.clone())).collect();
        all.extend(self.profiles.iter().map(|p| (p.name.clone(), format!("{}: {}", p.kind.label(), p.name))));
        all
    }

    fn warm_work(&self, root: &Path, idx: usize, build: Build, always: bool) -> Work {
        let t = &self.s.titles[idx];
        let (env, _) = self.run_env(idx, root, "", true);
        // The cache key is made of the translator's switches: only they decide
        // whether a cache is still good. Which cache it is counts too: a
        // warm-up into one folder does nothing for runs that read another.
        let mut sig_env: BTreeMap<String, String> = match &self.translator {
            Some(names) if !names.is_empty() => {
                env.iter().filter(|(n, _)| names.contains(*n)).map(|(n, v)| (n.clone(), v.clone())).collect()
            }
            _ => env.clone(),
        };
        if let Some(cache) = env.get("VIbe_CACHE_DIR") {
            sig_env.insert("VIbe_CACHE_DIR".into(), cache.clone());
        }
        Work::Warm {
            folder: t.folder.clone(),
            exe: build.exe(root),
            env,
            sig_env,
            previous: t.warm_signature,
            always,
            seconds_before: t.warm_seconds,
            total_before: t.warm_total,
        }
    }

    /// `VIbe warm <program>` with the `VIbe play` options that match title
    /// `idx`'s run options, and as `--set` every switch in which its run
    /// differs from `VIbe play`'s table (the base, the groups, one's own
    /// lines): `VIbe warm` starts from that table, and a pipeline made under
    /// other switches is not the one a run looks for.
    fn pipelines_work(&self, root: &Path, idx: usize) -> Result<Work, String> {
        let o = self.s.options_for(idx);
        let program = self.program(idx)?;
        let mut args = vec![program.display().to_string()];
        if o.console == Console::ModelS {
            args.push("--model-s".into());
        }
        args.extend(["--res".into(), o.picture.arg().into(), "--dlss".into(), o.dlss.arg().into()]);
        if (2..=6).contains(&o.framegen) {
            args.extend(["--framegen".into(), o.framegen.to_string()]);
        }
        if !o.framegen_ready {
            args.push("--no-framegen-ready".into());
        }
        args.extend(["--fps".into(), o.fps.clamp(1, 1000).to_string()]);
        let (run, _) = self.run_env(idx, root, "", true);
        let translator = self.translator.clone().unwrap_or_else(|| switches::translator_switches(root));
        for set in switches::warm_sets(&switches::play_table(root), &run, &translator) {
            args.extend(["--set".into(), set]);
        }
        let mut env: BTreeMap<String, String> = self.path_env(&self.s.titles[idx].folder).into_iter().collect();
        let (nvidia, found) = switches::nvidia_dir(&o, Some(root));
        if found {
            env.insert("VIbe_STREAMLINE_DIR".into(), nvidia.display().to_string());
        }
        Ok(Work::Pipelines { exe: o.build.exe(root), args, env })
    }

    fn launch(&mut self, idx: usize) {
        self.selected = Some(idx);
        let Some(root) = self.s.root() else {
            self.message = "Choose the VIbe folder under Settings first.".into();
            return;
        };
        let program = match self.program(idx) {
            Ok(p) => p,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        let o = self.s.options_for(idx);
        let t = self.s.titles[idx].clone();
        let stamp = jobs::stamp();
        let (env, capture_dir) = self.run_env(idx, &root, &stamp, false);
        if let Some(dir) = &capture_dir
            && let Err(e) = std::fs::create_dir_all(dir)
        {
            self.message = format!("The capture folder {} could not be made: {e}", dir.display());
            return;
        }
        // The DLSSG SM86 package's settings follow the run options.
        let mut dlssg_note = None;
        if o.dlss != DlssMode::Off {
            match crate::dlssg::prepare(&o.build.exe(&root), &crate::dlssg::source(&root), o.groups.contains(crate::dlssg::GROUP)) {
                Ok(note) => dlssg_note = note,
                Err(e) => {
                    self.message = e;
                    return;
                }
            }
        }
        let mut steps = Vec::new();
        if o.build_first {
            steps.push((o.build.label().to_owned(), self.build_work(o.build)));
        }
        if o.warm != WarmWhen::Never {
            steps.push(("Shader cache warm-up".to_owned(), self.warm_work(&root, idx, o.build, o.warm == WarmWhen::Always)));
        }
        let picture = if o.console == Console::ModelS { "its own size" } else { o.picture.arg() };
        steps.push((
            format!("{} ({}, {picture}, {})", t.name, o.console.label(), o.window.label()),
            Work::Run { exe: o.build.exe(&root), program, console: o.console.arg().into(), env, seconds: o.seconds },
        ));
        self.start(Plan { title: format!("Run: {}", t.name), root: root.clone(), steps, capture_dir });
        let (nvidia, found) = switches::nvidia_dir(&o, Some(&root));
        self.message = if o.dlss != DlssMode::Off && !found {
            format!(
                "DLSS is on, but NVIDIA's files are not in {}: this run uses the title's own upscaling. \
                 Download beside NVIDIA files (Settings) fetches them from NVIDIA, or choose their folder in the run options.",
                nvidia.display()
            )
        } else if let Some(note) = dlssg_note {
            note
        } else if switches::base(&root, o.base).is_empty() {
            format!(
                "The starting switches were not found in {}: this run gets the launcher's own switches only.",
                switches::base_source(&root, o.base).display()
            )
        } else {
            String::new()
        };
    }

    // ---- The window ----

    /// The bar along the top: the VIbe mark, then the three tabs in cells of
    /// one width along the bar's bottom edge, the row in the middle of the
    /// window where it has room; the chosen tab with the glass underline.
    /// Drawn on deep red ([`BAR_RED`]).
    fn top(&mut self, ui: &mut egui::Ui) {
        const TABS: [(Tab, &str); 4] =
            [(Tab::Library, "Library"), (Tab::Controls, "Controls"), (Tab::Builds, "Builds"), (Tab::Settings, "Settings")];
        // The scene and the lights behind the lettering go beneath what is
        // laid out here: their places are kept now, filled at the end.
        let backdrop = ui.painter().add(egui::Shape::Noop);
        let lights = ui.painter().add(egui::Shape::Noop);
        let mut lit: Vec<egui::Rect> = Vec::new();
        ui.add_space(SKY_ROOM);
        let full = ui.available_width();
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Max), |ui| {
            let start = ui.cursor().left();
            match &self.art {
                Some(art) => {
                    let t = &art.mark;
                    let size = egui::vec2(MARK_H * t.size()[0] as f32 / t.size()[1] as f32, MARK_H);
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    lit.push(rect);
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(t.id(), rect, uv, egui::Color32::WHITE);
                }
                None => {
                    ui.heading(egui::RichText::new("VIbe").size(30.0).color(egui::Color32::WHITE));
                }
            }
            let cell = match &self.art {
                Some(art) => {
                    let width = |t: &egui::TextureHandle| TAB_H * t.size()[0] as f32 / t.size()[1] as f32;
                    width(&art.library).max(width(&art.controls)).max(width(&art.builds)).max(width(&art.settings)) + TAB_ROOM
                }
                None => 120.0,
            };
            let used = ui.cursor().left() - start;
            ui.add_space(((full - TABS.len() as f32 * cell) / 2.0 - used).max(24.0));
            for (tab, name) in TABS {
                let chosen = self.tab == tab;
                let clicked = match &self.art {
                    Some(art) => {
                        let t = match tab {
                            Tab::Library => &art.library,
                            Tab::Controls => &art.controls,
                            Tab::Builds => &art.builds,
                            Tab::Settings => &art.settings,
                        };
                        let tab = glass_tab(ui, t, &art.underline, chosen, cell);
                        let word = TAB_H * t.size()[0] as f32 / t.size()[1] as f32;
                        lit.push(egui::Rect::from_center_size(tab.rect.center(), egui::vec2(word, TAB_H)));
                        tab.clicked()
                    }
                    None => ui
                        .add_sized([cell, TAB_H], egui::SelectableLabel::new(chosen, egui::RichText::new(name).size(18.0)))
                        .clicked(),
                };
                if clicked {
                    self.tab = tab;
                    self.editing = None;
                    self.mods_of = None;
                }
            }
        });
        if !self.message.is_empty() {
            ui.colored_label(egui::Color32::from_rgb(255, 200, 120), &self.message);
        }
        let used = ui.min_rect();
        let whole = ui.max_rect();
        let panel = egui::Rect::from_min_max(egui::pos2(whole.left() - 12.0, used.top() - 8.0), egui::pos2(whole.right() + 12.0, used.bottom()));
        if let Some((_, scene)) = &self.banner {
            ui.painter().set(backdrop, egui::Shape::image(scene.id(), panel, banner_uv(panel.size()), egui::Color32::WHITE));
        }
        ui.painter().set(lights, backlights(&lit));
    }

    /// List, grid or gallery, and Rescan: the Library's own row, above its titles.
    fn library_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // 0 list, 1 grid, 2 gallery.
            let mut view: u8 = if self.s.grid {
                1
            } else if self.s.gallery {
                2
            } else {
                0
            };
            ui.label("View");
            if choice(ui, "library-view", &mut view, &[(0, "List"), (1, "Grid"), (2, "Gallery")]) {
                self.s.grid = view == 1;
                self.s.gallery = view == 2;
                self.changed();
            }
            if ui.button("Rescan").on_hover_text("Look through the library folders again").clicked() {
                self.s.rescan();
                self.changed();
            }
        });
    }

    /// The job running title `i` (its run, or its build or warm-up before it), if one is.
    fn running_job(&self, i: usize) -> Option<usize> {
        let name = format!("Run: {}", self.s.titles.get(i)?.name);
        self.jobs.iter().rposition(|j| matches!(j.status(), Status::Running | Status::Waiting) && j.snapshot().0 == name)
    }

    /// A title's buttons: the row of the red gear, Stop and the green Launch,
    /// and the red Mods button beneath it, as wide as the row.
    fn title_buttons(&mut self, ui: &mut egui::Ui, i: usize) {
        ui.vertical(|ui| {
            let row = ui.horizontal(|ui| self.title_row(ui, i)).response.rect.width();
            let mods = egui::Button::new(egui::RichText::new("Mods").color(egui::Color32::WHITE).strong())
                .fill(egui::Color32::from_rgb(176, 32, 40))
                .min_size(egui::vec2(row, 24.0));
            if ui.add(mods).on_hover_text("This title's mods: the ones kept, turned on or off, and more to get").clicked() {
                self.mods_of = Some(i);
                self.editing = None;
                self.mods.note.clear();
            }
        });
    }

    /// The row of a title's buttons.
    fn title_row(&mut self, ui: &mut egui::Ui, i: usize) {
        if gear(ui).on_hover_text("This title's settings").clicked() {
            self.editing = Some(i);
            self.title_tab = TitleTab::Run;
            self.mods_of = None;
        }
        let job = self.running_job(i);
        let stop = egui::Button::new(egui::RichText::new("Stop").color(egui::Color32::WHITE).strong())
            .fill(egui::Color32::from_rgb(120, 34, 40))
            .min_size(egui::vec2(52.0, 26.0));
        let r = ui.add_enabled(job.is_some(), stop);
        let r = if job.is_none() { r.on_disabled_hover_text("Stops this title's run while it runs.") } else { r.on_hover_text("Stop this run") };
        if r.clicked()
            && let Some(n) = job
        {
            self.jobs[n].stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let running = jobs::GAME.load(std::sync::atomic::Ordering::Relaxed);
        let launch = egui::Button::new(egui::RichText::new("Launch").color(egui::Color32::WHITE).strong())
            .fill(GREEN)
            .min_size(egui::vec2(80.0, 26.0));
        let r = ui.add_enabled(!running && job.is_none(), launch);
        let r = if running { r.on_disabled_hover_text("A game is running (one at a time).") } else { r };
        if r.clicked() {
            self.launch(i);
        }
    }

    /// A title's cover at `size`, or its initials on an obsidian tile.
    fn cover_or_initials(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, i: usize, size: egui::Vec2) {
        let name = self.s.titles[i].name.clone();
        match self.s.titles[i].cover.clone().and_then(|c| self.cover(ctx, &c)) {
            Some(tex) => {
                ui.add(egui::Image::new(egui::load::SizedTexture::from_handle(&tex)).fit_to_exact_size(size));
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter().rect_filled(rect, 6.0, egui::Color32::from_rgb(28, 24, 38));
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    initials(&name),
                    egui::FontId::proportional(size.y * 0.18),
                    egui::Color32::from_rgb(154, 140, 196),
                );
            }
        }
    }

    /// The frame every title sits in, so its buttons read as its own.
    fn card(ui: &egui::Ui) -> egui::Frame {
        egui::Frame::group(ui.style()).fill(ui.visuals().faint_bg_color).inner_margin(10.0)
    }

    fn library(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.library_bar(ui);
        ui.add_space(4.0);
        let visible = self.visible();
        if visible.is_empty() {
            ui.label("No titles yet. Add a library folder under Settings.");
            return;
        }
        egui::ScrollArea::vertical().id_salt("titles").show(ui, |ui| {
            if self.s.grid {
                // Framed tiles: a small cover, the name and folder, and the
                // title's own buttons, all inside one frame.
                let per_row = ((ui.available_width() / 380.0).floor() as usize).max(1);
                egui::Grid::new("grid").spacing([12.0, 12.0]).show(ui, |ui| {
                    for (n, &i) in visible.iter().enumerate() {
                        Self::card(ui).show(ui, |ui| {
                            ui.set_width(340.0);
                            ui.horizontal(|ui| {
                                self.cover_or_initials(ctx, ui, i, egui::vec2(72.0, 96.0));
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&self.s.titles[i].name).strong().size(16.0));
                                    ui.label(egui::RichText::new(self.s.titles[i].folder.display().to_string()).weak().small());
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| self.title_buttons(ui, i));
                                });
                            });
                        });
                        if (n + 1) % per_row == 0 {
                            ui.end_row();
                        }
                    }
                });
            } else if self.s.gallery {
                let per_row = ((ui.available_width() / 220.0).floor() as usize).max(1);
                egui::Grid::new("gallery").spacing([14.0, 16.0]).show(ui, |ui| {
                    for (n, &i) in visible.iter().enumerate() {
                        Self::card(ui).show(ui, |ui| {
                            ui.set_width(180.0);
                            ui.vertical(|ui| {
                                self.cover_or_initials(ctx, ui, i, egui::vec2(180.0, 240.0));
                                ui.label(egui::RichText::new(&self.s.titles[i].name).strong());
                                ui.horizontal(|ui| self.title_buttons(ui, i));
                            });
                        });
                        if (n + 1) % per_row == 0 {
                            ui.end_row();
                        }
                    }
                });
            } else {
                for &i in &visible {
                    Self::card(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            self.title_buttons(ui, i);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(&self.s.titles[i].name).strong());
                                ui.label(egui::RichText::new(self.s.titles[i].folder.display().to_string()).weak().small());
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        });
    }

    /// The mod manager of the title whose Mods button was pressed, as a page
    /// in the Library's place: its mods
    /// (kept, on or off, where they are placed), and more to get.
    fn mods_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        use std::sync::mpsc::TryRecvError;
        let Some(i) = self.mods_of.filter(|&i| i < self.s.titles.len()) else {
            self.mods_of = None;
            return;
        };
        let name = self.s.titles[i].name.clone();
        let key = self.s.titles[i].folder.display().to_string();
        let dir = mods::folder(self.s.data_root.as_deref(), &name);
        // What threads of their own have brought.
        if let Some(rx) = &self.mods.list_rx {
            match rx.try_recv() {
                Ok(list) => {
                    self.mods.list = Some(list);
                    self.mods.list_rx = None;
                }
                Err(TryRecvError::Disconnected) => self.mods.list_rx = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        if let Some(rx) = &self.mods.work_rx {
            match rx.try_recv() {
                Ok(Ok(m)) => {
                    self.mods.note = format!(
                        "Got {}{}. It is off until turned on.",
                        m.name,
                        if m.checked { ", and it matches its release's SHA-256" } else { " (its release gives no SHA-256 to check it by)" }
                    );
                    self.s.mods.entry(key.clone()).or_default().list.push(m);
                    self.mods.getting = false;
                    self.mods.work_rx = None;
                    self.dirty = true;
                }
                Ok(Err((why, page))) => {
                    self.mods.note = format!("Not fetched: {why}.");
                    open_page(&page);
                    self.mods.work_rx = None;
                }
                Err(TryRecvError::Disconnected) => self.mods.work_rx = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        let busy = self.mods.work_rx.is_some();
        let back = page_head(ui, &format!("{name}: mods"));
        {
            {
                ui.horizontal(|ui| {
                    if page_tab(ui, !self.mods.getting, "This title's mods") {
                        self.mods.getting = false;
                    }
                    if page_tab(ui, self.mods.getting, "Get mods") {
                        self.mods.getting = true;
                    }
                });
                ui.separator();
                ui.label(egui::RichText::new(mods::WARNING).color(WARN).small());
                if !self.mods.note.is_empty() {
                    ui.label(egui::RichText::new(&self.mods.note).weak());
                }
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Fetching a mod…");
                    });
                }
                ui.add_space(4.0);
                if self.mods.getting {
                    self.mods_get(ui, &key, &dir, busy);
                } else {
                    self.mods_kept(ui, &key, &dir, busy);
                }
            }
        }
        if back {
            self.mods_of = None;
        }
    }

    /// The mods kept for a title: where they are placed, each one's switch,
    /// and adding one from a file.
    fn mods_kept(&mut self, ui: &mut egui::Ui, key: &str, dir: &Path, busy: bool) {
        let mut entry = self.s.mods.get(key).cloned().unwrap_or_default();
        let mut changed = false;
        ui.label(egui::RichText::new(
            "VIbe loads the mods turned on here when this title is launched: their .dll and .asi programs, before the title starts. \
             Most mods are made for other builds and may do nothing, or stop the title, under VIbe. \
             For another build, choose its mods folder below and Apply.",
        ).weak());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Another build's mods folder");
            changed |= ui.add(egui::TextEdit::singleline(&mut entry.target).desired_width(300.0).hint_text("none chosen")).changed();
            if ui.button("Browse…").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                entry.target = p.display().to_string();
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            for (label, path) in mods::known_targets() {
                if ui.small_button(label).on_hover_text(path.display().to_string()).clicked() {
                    entry.target = path.display().to_string();
                    changed = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new(egui::RichText::new("Add a file…").strong()).min_size(egui::vec2(110.0, 28.0))).on_hover_text("A mod's zip or its file, from this PC").clicked()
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
            if ui.add(egui::Button::new("Open the mods' folder").min_size(egui::vec2(0.0, 28.0))).clicked() {
                let _ = std::fs::create_dir_all(dir);
                open(dir);
            }
            let target = entry.target.trim().to_owned();
            let r = ui.add_enabled(!target.is_empty(), egui::Button::new(egui::RichText::new("Apply").strong().color(egui::Color32::WHITE)).fill(GREEN).min_size(egui::vec2(90.0, 28.0)));
            if r.on_hover_text("Places the mods turned on into the build's mods folder, and takes out the ones turned off").clicked() {
                self.mods.note = match mods::apply(&mut entry.list, dir, Path::new(&target)) {
                    Ok(said) => said,
                    Err(e) => format!("Not applied: {e}"),
                };
                changed = true;
            }
        });
        ui.separator();
        if entry.list.is_empty() {
            ui.label(egui::RichText::new("No mods yet. Add a file, or see Get mods.").weak());
        }
        let mut gone = None;
        egui::ScrollArea::vertical().id_salt("mods-kept").show(ui, |ui| {
            for (n, m) in entry.list.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= toggle(ui, &mut m.enabled, "").changed();
                    ui.label(egui::RichText::new(&m.name).strong());
                    let count = mods::files(&dir.join(&m.folder)).len();
                    let placed = if m.placed.is_empty() { String::new() } else { format!(", {} placed", m.placed.len()) };
                    ui.label(egui::RichText::new(format!("{count} file(s){placed}")).weak().small());
                    if !m.from.is_empty() && ui.small_button("Page").on_hover_text(&m.from).clicked() {
                        open_page(&m.from);
                    }
                    if ui.small_button("Remove").on_hover_text("Takes its placed files out and deletes its folder").clicked() {
                        gone = Some(n);
                    }
                });
            }
        });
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

    /// The mods on the forge a VTLE build's community keeps them on, and one
    /// fetched from its repository's newest release.
    fn mods_get(&mut self, ui: &mut egui::Ui, key: &str, dir: &Path, busy: bool) {
        ui.label(egui::RichText::new(
            "From the forge where a VTLE build and its community's mods are kept (credit to the VTLE Project teams). A mod comes from its repository's \
             newest release and is checked against the release's SHA-256 list when it has one.",
        ).weak());
        ui.horizontal(|ui| {
            if ui.add_enabled(mods::FORGE.is_set(), egui::Button::new("Open the forge")).clicked() {
                open_page(&mods::FORGE.to_string());
            }
            if ui.add_enabled(self.mods.list_rx.is_none(), egui::Button::new("Read the list again")).clicked() {
                self.mods.list = None;
            }
            ui.label("Find");
            let _ = ui.add(egui::TextEdit::singleline(&mut self.mods.filter).desired_width(200.0));
        });
        if self.mods.list.is_none() && self.mods.list_rx.is_none() {
            let (tx, rx) = channel();
            self.mods.list_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(mods::fetch_list());
            });
        }
        ui.separator();
        let want = self.mods.filter.trim().to_lowercase();
        let mut get = None;
        match &self.mods.list {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading the forge's list…");
                });
            }
            Some(Err(e)) => {
                ui.label(egui::RichText::new(format!("{e}. The forge can still be opened.")).color(WARN));
            }
            Some(Ok(list)) => {
                egui::ScrollArea::vertical().id_salt("mods-get").show(ui, |ui| {
                    let shown = |l: &&mods::Listing| want.is_empty() || l.repo.to_lowercase().contains(&want) || l.about.to_lowercase().contains(&want);
                    for l in list.iter().filter(shown) {
                        ui.horizontal(|ui| {
                            let r = ui.add_enabled(!busy, egui::Button::new("Download"));
                            if r.on_hover_text("Fetches the newest release's zip or mod file from its repository").clicked() {
                                get = Some(l.repo.clone());
                            }
                            if ui.small_button("Page").on_hover_text(l.page()).clicked() {
                                open_page(&l.page());
                            }
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(&l.repo).strong());
                                if !l.about.is_empty() {
                                    ui.label(egui::RichText::new(&l.about).weak().small());
                                }
                            });
                        });
                    }
                });
            }
        }
        if let Some(repo) = get {
            let (tx, rx) = channel();
            self.mods.work_rx = Some(rx);
            self.mods.note.clear();
            let taken = self.s.mods.get(key).map(|t| t.list.clone()).unwrap_or_default();
            let dir = dir.to_path_buf();
            std::thread::spawn(move || {
                let _ = tx.send(mods::get(&repo, &dir, &taken));
            });
        }
    }

    /// The settings of the title whose gear was pressed, as a page in the
    /// Library's place: this title's
    /// run options (the first tab), the shared run options, and its details.
    fn title_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let Some(i) = self.editing.filter(|&i| i < self.s.titles.len()) else {
            self.editing = None;
            return;
        };
        let name = self.s.titles[i].name.clone();
        let back = page_head(ui, &format!("{name}: settings"));
        {
            {
                ui.horizontal(|ui| {
                    for (tab, label) in [(TitleTab::Run, "Run options"), (TitleTab::Shared, "Shared run options"), (TitleTab::Details, "Details")] {
                        if page_tab(ui, self.title_tab == tab, label) {
                            self.title_tab = tab;
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt(("title-settings-scroll", i)).show(ui, |ui| match self.title_tab {
                    TitleTab::Run => self.title_run(ui, i),
                    TitleTab::Shared => self.shared_run(ui),
                    TitleTab::Details => {
                        if let Some(tex) = self.s.titles[i].cover.clone().and_then(|c| self.cover(ctx, &c)) {
                            ui.add(egui::Image::new(egui::load::SizedTexture::from_handle(&tex)).fit_to_exact_size(egui::vec2(90.0, 120.0)));
                        }
                        self.metadata(ui, i);
                    }
                });
            }
        }
        if back {
            self.editing = None;
        }
    }

    /// Title `i`'s run options: the shared ones, or its own; then every
    /// switch its next run gets.
    fn title_run(&mut self, ui: &mut egui::Ui, i: usize) {
        let mut own = self.s.titles[i].run.is_some();
        if toggle(ui, &mut own, "This title has its own run options")
            .on_hover_text(
                "Off: it uses the shared run options (the next tab), as every title without its own does. \
                 On: it starts from a copy of them, and changes here are this title's alone.",
            )
            .changed()
        {
            self.s.titles[i].run = own.then(|| self.s.launch.clone());
            self.changed();
        }
        ui.add_space(6.0);
        let root = self.s.root();
        let names = self.profile_choices();
        let mut download = false;
        let changed = match &mut self.s.titles[i].run {
            Some(o) => {
                ui.label(egui::RichText::new("Used by this title's Launch button only.").weak());
                ui.add_space(4.0);
                run_options_ui(ui, o, root.as_deref(), "title", &mut download, &names, &mut self.heap)
            }
            None => {
                ui.label(egui::RichText::new("This title uses the shared run options. Turn the switch above on to give it its own.").weak());
                false
            }
        };
        if changed {
            self.changed();
        }
        if download {
            self.download_nvidia();
        }
        if let Some(root) = root {
            ui.add_space(8.0);
            ui.collapsing("Every switch this title's next run gets", |ui| {
                let (env, _) = self.run_env(i, &root, "STAMP", false);
                ui.label(
                    egui::RichText::new(
                        "The starting switches, the test groups, the run options, the scripted presses and captures, your own \
                         lines and the title's paths, in that order (later ones win). Any other VIbe_ variable the launcher \
                         was started with is left out.",
                    )
                    .weak(),
                );
                for (n, v) in &env {
                    ui.label(egui::RichText::new(format!("{n}={v}")).monospace().small());
                }
            });
        }
    }

    /// The shared run options: every title without its own uses them.
    fn shared_run(&mut self, ui: &mut egui::Ui) {
        let users = self.s.titles.iter().filter(|t| t.run.is_none() && !t.hidden).count();
        ui.label(egui::RichText::new(format!("Every title without its own run options uses these ({users} in the library now).")).weak());
        ui.add_space(4.0);
        let root = self.s.root();
        let names = self.profile_choices();
        let mut download = false;
        if run_options_ui(ui, &mut self.s.launch, root.as_deref(), "shared", &mut download, &names, &mut self.heap) {
            self.changed();
        }
        if download {
            self.download_nvidia();
        }
    }

    fn metadata(&mut self, ui: &mut egui::Ui, i: usize) {
        let mut changed = false;
        egui::Grid::new("meta").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            let t = &mut self.s.titles[i];
            ui.label("Name");
            changed |= ui.text_edit_singleline(&mut t.name).changed();
            ui.end_row();
            ui.label("Cover");
            ui.horizontal(|ui| {
                ui.label(t.cover.as_ref().map_or("none".into(), |c| c.display().to_string()));
                if ui.button("Choose…").clicked()
                    && let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg"]).set_directory(&t.folder).pick_file()
                {
                    t.cover = Some(p);
                    changed = true;
                }
                if t.cover.is_some() && ui.button("Clear").clicked() {
                    t.cover = None;
                    changed = true;
                }
            });
            ui.end_row();
            ui.label("Program").on_hover_text("The title's executable. Not chosen: the largest program in its folder, as VIbe play picks it.");
            ui.vertical(|ui| {
                let found = programs(&t.folder);
                let largest = largest_program(&t.folder);
                let name = |p: &Path| p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                ui.label(match (&t.exe, &largest) {
                    (Some(p), _) => name(p),
                    (None, Some(p)) => format!("{} (the largest)", name(p)),
                    (None, None) => "none found".into(),
                });
                if found.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        if ui.selectable_label(t.exe.is_none(), "The largest").clicked() {
                            t.exe = None;
                            changed = true;
                        }
                        for p in &found {
                            if ui.selectable_label(t.exe.as_ref() == Some(p), name(p)).clicked() {
                                t.exe = Some(p.clone());
                                changed = true;
                            }
                        }
                    });
                }
            });
            ui.end_row();
            ui.label("Scripted presses").on_hover_text(
                "VIbe_KEYS, used when the run options say so: seconds:key pairs after input starts, each held 0.2 s, e.g. \
                 10:Enter,12.5:Enter; from-to:key holds it all that time (20-24:Up). Keys: Enter, Esc, Tab, Back, Up, Down, \
                 Left, Right, or a letter or digit.",
            );
            changed |= ui.add(egui::TextEdit::singleline(&mut t.keys).hint_text("10:Enter,12.5:Enter")).changed();
            ui.end_row();
            ui.label("Notes");
            changed |= ui.text_edit_multiline(&mut t.notes).changed();
            ui.end_row();
            ui.label("Last warm-up");
            ui.label(match (t.warm_seconds, t.warm_total) {
                (Some(s), Some(n)) => format!("{n} shaders in {}", clock(Duration::from_secs_f64(s))),
                _ => "none yet".into(),
            });
            ui.end_row();
            ui.label("Hidden");
            changed |= toggle(ui, &mut t.hidden, "Hide from the library").changed();
            ui.end_row();
        });
        if changed {
            self.changed();
        }
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        let Some(root) = self.s.root() else {
            ui.label("Choose the VIbe folder above first.");
            return;
        };
        let title = self.selected.filter(|&i| i < self.s.titles.len());
        ui.horizontal_wrapped(|ui| {
            ui.label("Title for the tools:");
            for i in self.visible() {
                if ui.selectable_label(self.selected == Some(i), &self.s.titles[i].name).clicked() {
                    self.selected = Some(i);
                }
            }
        });
        ui.label(
            egui::RichText::new("Tools run beside each other and beside a game; builds and tests wait their turn for the build folder.")
                .weak(),
        );
        ui.add_space(6.0);
        let one = |title: &str, root: &Path, name: &str, w: Work| Plan {
            title: title.into(),
            root: root.to_path_buf(),
            steps: vec![(name.into(), w)],
            capture_dir: None,
        };
        let mut plans = Vec::new();
        egui::Grid::new("tools").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            for b in [Build::Release, Build::Diag] {
                if ui.button(b.label()).clicked() {
                    plans.push(one(b.label(), &root, b.label(), self.build_work(b)));
                }
                wrapped(ui, format!("cargo {}", b.cargo_args().join(" ")));
                ui.end_row();
            }
            if ui.button("Translator tests").clicked() {
                let args = ["test", "--release", "--locked", "-p", "VIbe-shader"].map(str::to_owned).to_vec();
                plans.push(one("Translator tests", &root, "cargo test -p VIbe-shader", Work::Test { args }));
            }
            wrapped(ui, "The shader translator's own tests.");
            ui.end_row();
            let exe = |s: &Settings, i: usize| s.options_for(i).build.exe(&root);
            ui.add_enabled_ui(title.is_some(), |ui| {
                if ui.button("Warm the shader cache").clicked()
                    && let Some(i) = title
                {
                    let w = self.warm_work(&root, i, self.s.options_for(i).build, true);
                    plans.push(one(&format!("Warm-up: {}", self.s.titles[i].name), &root, "Shader cache warm-up", w));
                }
            });
            wrapped(ui, "VIbe shaders: every shader of the chosen title translated ahead of a run, with its run's switches.");
            ui.end_row();
            ui.add_enabled_ui(title.is_some(), |ui| {
                if ui.button("Make the pipelines ahead").clicked()
                    && let Some(i) = title
                {
                    match self.pipelines_work(&root, i) {
                        Ok(w) => plans.push(one(&format!("Pipelines: {}", self.s.titles[i].name), &root, "VIbe warm", w)),
                        Err(e) => self.message = e,
                    }
                }
            });
            wrapped(
                ui,
                "VIbe warm: every pipeline earlier runs wrote down, made ahead, under exactly the switches the chosen \
                 title's runs get (its run options as play options, every other difference from VIbe play's table as \
                 --set). Start it while no game runs: it stops when memory runs short. Its progress shows in the Shader \
                 warm-up box.",
            );
            ui.end_row();
            ui.add_enabled_ui(title.is_some(), |ui| {
                if ui.button("Translator report").clicked()
                    && let Some(i) = title
                {
                    let (env, _) = self.run_env(i, &root, "", true);
                    let args = vec!["translate".to_owned(), self.s.titles[i].folder.display().to_string()];
                    let w = Work::Tool { exe: exe(&self.s, i), args, env, log: "translate".into() };
                    plans.push(one(&format!("Translator report: {}", self.s.titles[i].name), &root, "VIbe translate", w));
                }
            });
            wrapped(ui, "VIbe translate: every shader of the chosen title through the translator, and what it cannot handle yet.");
            ui.end_row();
            ui.add_enabled_ui(title.is_some(), |ui| {
                if ui.button("Import census").clicked()
                    && let Some(i) = title
                {
                    let env = self.path_env(&self.s.titles[i].folder).into_iter().collect();
                    let args = vec!["census".to_owned(), self.s.titles[i].folder.display().to_string(), "--missing".into()];
                    let w = Work::Tool { exe: exe(&self.s, i), args, env, log: "census".into() };
                    plans.push(one(&format!("Import census: {}", self.s.titles[i].name), &root, "VIbe census --missing", w));
                }
            });
            wrapped(ui, "VIbe census: which of the chosen title's imports VIbe covers, and every one still missing.");
            ui.end_row();
            if ui.button("Configuration check").clicked() {
                let w = Work::Tool { exe: Build::Release.exe(&root), args: vec!["config".into()], env: self.plain_env(), log: "config".into() };
                plans.push(one("Configuration check", &root, "VIbe config", w));
            }
            wrapped(ui, "VIbe config: the folders VIbe uses (VIbe.toml and the launcher's paths) and whether they are right.");
            ui.end_row();
            if ui.button("Upscaler check").clicked() {
                let o = self.s.launch.clone();
                let (nvidia, _) = switches::nvidia_dir(&o, Some(&root));
                let mut env = self.plain_env();
                env.insert("VIbe_STREAMLINE_DIR".into(), nvidia.display().to_string());
                if o.dlss != DlssMode::Off {
                    env.insert("VIbe_DLSS_MODE".into(), o.dlss.arg().into());
                }
                if o.dlss_preset != DlssPreset::Default {
                    env.insert("VIbe_DLSS_PRESET".into(), o.dlss_preset.env().into());
                }
                let w = Work::Tool { exe: Build::Release.exe(&root), args: vec!["upscaler-check".into()], env, log: "upscaler".into() };
                plans.push(one("Upscaler check", &root, "VIbe upscaler-check", w));
            }
            wrapped(ui, "VIbe upscaler-check: whether NVIDIA's files load and what this card supports (the shared run options' folder and mode).");
            ui.end_row();
            if ui.button("Copy crash symbols").clicked() {
                let d = root.join("target").join("diag");
                let s = settings::runs_dir().join("sym");
                let files = vec![(d.join("VIbe.exe"), s.join("VIbe.exe")), (d.join("VIbe.pdb"), s.join("VIbe.pdb"))];
                plans.push(one("Crash symbols", &root, "Copying the diagnostics build", Work::Copy { files }));
            }
            wrapped(ui, "Copies the diagnostics build and its symbols beside the logs (runs\\sym), to read crash stacks.");
            ui.end_row();
            if ui.button("Open the runs folder").clicked() {
                let dir = settings::runs_dir();
                let _ = std::fs::create_dir_all(&dir);
                open(&dir);
            }
            wrapped(ui, format!("Logs, captures and symbols: {}", settings::runs_dir().display()));
            ui.end_row();
        });
        for p in plans {
            self.start(p);
        }
    }

    /// The Settings tab: its groups, each opened and shut by its header.
    fn settings_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("settings-page").show(ui, |ui| {
            ui.label(egui::RichText::new("Click a group to open or close it.").weak());
            ui.add_space(6.0);
            group(ui, "General", "The VIbe folder, the start-up mark and hidden titles.", true, |ui| self.settings_general(ui));
            group(ui, "Storage and folders", "Vibe-Data, the library's folders, the shader cache and save data.", true, |ui| {
                self.settings_storage(ui)
            });
            group(
                ui,
                "Picture, DLSS and run",
                "The shared run options: console profile, picture size, window, Controls profile, DLSS, frame generation and \
                 the build a run uses. A title with its own run options keeps them (its gear).",
                false,
                |ui| self.shared_run(ui),
            );
            group(ui, "Downloads", "NVIDIA's files for DLSS, and the programs VIbe needs but does not ship.", false, |ui| {
                self.settings_downloads(ui)
            });
            group(ui, "Updates", "New commits from VIbe's repository on GitHub, through git.", false, |ui| self.updates(ui));
            group(
                ui,
                "Builds and tools",
                "Builds, tests, warm-ups and VIbe's own checks; they run beside a game, and their progress shows at the top of the \
                 Library.",
                false,
                |ui| self.tools(ui),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Every path should be outside the VIbe folder; nothing about your titles is kept in it. These settings live in \
                     %APPDATA%\\VIbe\\launcher.toml, the logs in %LOCALAPPDATA%\\VIbe\\launcher\\runs.",
                )
                .weak(),
            );
        });
    }

    /// The Builds tab: other projects' builds in buildwatch.online's ranking,
    /// as a grid of cards, each with its download button; the chosen one's
    /// details beneath.
    fn builds_tab(&mut self, ui: &mut egui::Ui) {
        self.outside_poll(ui.ctx());
        if self.outside.listed.is_none() && self.outside.listing.is_none() {
            self.outside_list(ui.ctx());
        }
        let rows = match &self.outside.listed {
            Some(Ok(l)) => builds::ranked(Some(l)),
            _ => builds::ranked(None),
        };
        let data_root = self.s.data_root.clone().filter(|r| r.is_dir());
        egui::ScrollArea::vertical().id_salt("builds-tab").show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "VIbe's launcher runs VIbe from the start, but here are other builds and their rankings based off of \
                     buildwatch.",
                )
                .size(17.0),
            );
            ui.add_space(2.0);
            ui.label(egui::RichText::new(builds::WARNING).strong().color(WARN));
            ui.label(
                egui::RichText::new(
                    "Every download, build and start is shown first, with what it does. A build with public source is \
                     downloaded with git into Vibe-Data\\Builds and built as its creators say; one that ships its own \
                     programs opens its download page in the browser.",
                )
                .weak(),
            );
            ui.horizontal(|ui| {
                if ui.button("buildwatch.online").on_hover_text(builds::BUILDWATCH).clicked() {
                    open_page(builds::BUILDWATCH);
                }
                if self.outside.listing.is_some() {
                    ui.spinner();
                    ui.label(egui::RichText::new("reading its ranking").weak());
                } else {
                    match &self.outside.listed {
                        Some(Ok(l)) => ui.label(egui::RichText::new(format!("{} projects ranked there now", l.len())).weak()),
                        Some(Err(e)) => ui.label(egui::RichText::new(format!("{e}: shown in its order of 7 December")).weak()),
                        None => ui.label(""),
                    };
                    if ui.button("Read it again").clicked() {
                        self.outside_list(ui.ctx());
                    }
                }
            });
            if data_root.is_none() {
                ui.label(
                    "Make Vibe-Data first (Settings, Storage and folders): each build is downloaded into a folder of its own in \
                     Vibe-Data\\Builds, apart from VIbe's.",
                );
            }
            ui.add_space(10.0);
            let gap = 10.0;
            let full = ui.available_width();
            let columns = ((full + gap) / (CARD_W + gap)).floor().max(1.0) as usize;
            let width = (full - gap * (columns as f32 - 1.0)) / columns as f32;
            for row in rows.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for r in row {
                        self.build_card(ui, r, width, data_root.as_deref());
                    }
                });
                ui.add_space(gap);
            }
            let chosen = rows.iter().find(|r| self.outside.selected.as_deref() == Some(r.key().as_str()));
            if let Some(r) = chosen {
                ui.add_space(4.0);
                egui::Frame::group(ui.style()).inner_margin(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let place = r.rank.map_or(String::new(), |n| format!("#{n}  "));
                    ui.heading(format!("{place}{}", r.name()));
                    self.build_details(ui, r, data_root.as_deref());
                });
            }
        });
        self.outside_confirm(ui.ctx());
    }

    /// One build's card: the green download button on its left, its picture,
    /// place, name, maker, score and state. A click elsewhere on it shows its
    /// details beneath the grid.
    fn build_card(&mut self, ui: &mut egui::Ui, r: &builds::Ranked, width: f32, data_root: Option<&Path>) {
        let key = r.key();
        let chosen = self.outside.selected.as_deref() == Some(key.as_str());
        let (rect, card) = ui.allocate_exact_size(egui::vec2(width, CARD_H), egui::Sense::click());
        let fill = if card.hovered() { egui::Color32::from_rgb(40, 34, 46) } else { egui::Color32::from_rgb(30, 26, 36) };
        let edge = if chosen { egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(220, 60, 60)) } else { egui::Stroke::new(1.0_f32, egui::Color32::from_gray(60)) };
        ui.painter().rect_filled(rect, 8.0, fill);
        ui.painter().rect_stroke(rect, 8.0, edge, egui::StrokeKind::Inside);
        let inner = rect.shrink(10.0);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
        // Its words take no clicks: a click on them chooses the card.
        c.style_mut().interaction.selectable_labels = false;
        // The download button: the source with git for a build built here,
        // else its page (VIbe downloads no programs).
        let (can, tip) = match (r.source(), r.page()) {
            (Some(_), _) if data_root.is_none() => (true, "Download its source (make Vibe-Data first: Settings, Storage and folders)".to_owned()),
            (Some(url), _) => (true, format!("Download its source with git ({url}), to build it here")),
            (None, Some(page)) => (true, format!("Open its download page ({page}): it ships its own programs")),
            (None, None) => (false, "buildwatch.online gives no link for it".to_owned()),
        };
        let down = download_button(&mut c, can).on_hover_text(tip).clicked();
        c.add_space(10.0);
        let size = egui::vec2(PICTURE, PICTURE);
        let (at, _) = c.allocate_exact_size(size, egui::Sense::hover());
        match r.picture().and_then(|url| self.picture(c.ctx(), &url)) {
            Some(t) => egui::Image::new(&t).corner_radius(8.0).paint_at(&c, at),
            None => {
                c.painter().rect_filled(at, 8.0, egui::Color32::from_rgb(60, 22, 28));
                c.painter().text(at.center(), egui::Align2::CENTER_CENTER, initials(r.name()), egui::FontId::proportional(20.0), egui::Color32::from_gray(220));
            }
        }
        c.add_space(10.0);
        c.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                let place = r.rank.map_or_else(|| "–".to_owned(), |n| format!("#{n}"));
                ui.label(egui::RichText::new(place).size(18.0).strong().color(egui::Color32::from_rgb(235, 90, 80)));
                ui.label(egui::RichText::new(r.name()).size(16.0).strong());
            });
            ui.label(egui::RichText::new(format!("by {}", r.author())).weak());
            ui.horizontal(|ui| {
                if let Some(l) = &r.listed {
                    if let Some(score) = l.score {
                        ui.label(egui::RichText::new(format!("{score}%")).strong().color(egui::Color32::from_rgb(110, 200, 120)));
                    }
                    let what: Vec<&str> = [l.status.as_str(), l.vendor.as_str(), l.os.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
                    ui.label(what.join(" · "));
                    if l.verified {
                        ui.label(egui::RichText::new("✔").color(egui::Color32::from_rgb(110, 200, 120))).on_hover_text("Verified on buildwatch.online");
                    }
                }
            });
            let how = match (r.source(), r.project.is_some_and(|p| !p.build.is_empty())) {
                (Some(_), true) => "built here from its source",
                (Some(_), false) => "its source, run by its script",
                (None, _) => "a link to its programs",
            };
            ui.label(egui::RichText::new(how).weak().small());
        });
        if down {
            self.build_download(r, data_root);
        } else if card.clicked() {
            self.outside.selected = if chosen { None } else { Some(key) };
        }
    }

    /// The download button's step: the source with git, or the build's page,
    /// both shown with the warning first.
    fn build_download(&mut self, r: &builds::Ranked, data_root: Option<&Path>) {
        match (r.project, r.source(), r.page()) {
            (Some(project), Some(url), _) => {
                let Some(root) = data_root else {
                    self.message = "Make Vibe-Data first (Settings, Storage and folders): each build gets a folder of its own there.".into();
                    return;
                };
                let dir = builds::folder(root, project.id);
                let fetched = dir.join("source").join(".git").is_dir();
                let version = self.s.builds.get(project.id).map(|c| c.version.clone()).unwrap_or_default();
                self.outside_fetch(project, url, &dir, fetched, &version);
                self.outside.selected = Some(r.key());
            }
            (_, _, Some(page)) => {
                self.outside.pending = Some(Pending {
                    what: format!("Open {}'s download page", r.name()),
                    intro: "It opens, in the browser:",
                    lines: vec![page.to_owned()],
                    act: Act::Open(page.to_owned()),
                });
            }
            _ => {}
        }
    }

    /// A build's details beneath the grid: what buildwatch.online says, its
    /// page, and for one with source what it needs, its folder, version,
    /// build, start and mods.
    fn build_details(&mut self, ui: &mut egui::Ui, r: &builds::Ranked, data_root: Option<&Path>) {
        if let Some(l) = &r.listed {
            if !l.desc.is_empty() {
                ui.label(egui::RichText::new(&l.desc).weak());
            }
            let when = l.updated.replace('T', " ");
            ui.label(
                egui::RichText::new(format!(
                    "On buildwatch.online: {}updated {}",
                    if l.verified { "verified, " } else { "" },
                    when.trim_end_matches('Z')
                ))
                .weak(),
            );
        }
        let Some(project) = r.project else {
            if let Some(page) = r.page()
                && ui.button("Its page").on_hover_text(page).clicked()
            {
                open_page(page);
            }
            return;
        };
        if !project.note.is_empty() {
            ui.label(project.note);
        }
        if let Some(page) = r.page()
            && ui.button("Its page").on_hover_text(page).clicked()
        {
            open_page(page);
        }
        let Some(url) = project.git else { return };
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Needs");
            for need in project.needs {
                let have = builds::have(need);
                ui.label(need.name);
                found_label(ui, have);
                if !have && ui.small_button("Download page").on_hover_text(need.page).clicked() {
                    open_page(need.page);
                }
                ui.add_space(10.0);
            }
        });
        let Some(root) = data_root else { return };
        let dir = builds::folder(root, project.id);
        let source = dir.join("source");
        let fetched = source.join(".git").is_dir();
        ui.horizontal(|ui| {
            ui.label("Folder");
            ui.label(dir.display().to_string());
            if dir.is_dir() && ui.small_button("Open").clicked() {
                open(&dir);
            }
        });
        self.build_versions(ui, project, url);
        let choice = self.s.builds.get(project.id).cloned().unwrap_or_default();
        let (mut fetch, mut build, mut start) = (false, false, None);
        ui.horizontal(|ui| {
            let label = if fetched { "Download again" } else { "Download its source" };
            let about = "With git, at the version chosen, into its folder's source. The source folder is the launcher's: changes made in it are replaced.";
            if ui.button(label).on_hover_text(about).clicked() {
                fetch = true;
            }
            if !project.build.is_empty()
                && ui.add_enabled(fetched, egui::Button::new("Build")).on_hover_text(project.build.join("\n")).clicked()
            {
                build = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Title to start").on_hover_text("The library title Start gives the build ({game} in its start line).");
            let shown = self.outside.game.and_then(|i| self.s.titles.get(i)).map_or_else(|| "choose one".to_owned(), |t| t.name.clone());
            egui::ComboBox::from_id_salt(("outside-game", project.id)).selected_text(shown).show_ui(ui, |ui| {
                for (i, t) in self.s.titles.iter().enumerate().filter(|(_, t)| !t.hidden) {
                    ui.selectable_value(&mut self.outside.game, Some(i), &t.name);
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("Start with");
            let mut line = if choice.run.is_empty() { project.run.to_owned() } else { choice.run.clone() };
            let edit = egui::TextEdit::singleline(&mut line)
                .desired_width(520.0)
                .hint_text("the command its docs give; {game} is the title's program");
            if ui.add(edit).changed() {
                self.s.builds.entry(project.id.into()).or_default().run = if line == project.run { String::new() } else { line.clone() };
                self.changed();
            }
            if ui.add_enabled(fetched && !line.trim().is_empty(), egui::Button::new("Start")).clicked() {
                start = Some(line);
            }
        });
        if !project.mods.is_empty() {
            let mods = builds::expand(project.mods);
            ui.horizontal(|ui| {
                ui.label("Mods").on_hover_text("Where it loads mods from, as its README says. VIbe puts nothing in it.");
                ui.label(mods.display().to_string());
                if ui.small_button("Open").on_hover_text("Made first if missing, as an empty folder.").clicked() {
                    let _ = std::fs::create_dir_all(&mods);
                    open(&mods);
                }
            });
        }
        if fetch {
            self.outside_fetch(project, url, &dir, fetched, &choice.version);
        }
        if build {
            self.outside_build(project, &source);
        }
        if let Some(line) = start {
            self.outside_start(project, &source, &line);
        }
    }

    /// A build's picture once fetched (kept in the launcher's pictures folder),
    /// fetched on a thread of its own the first time.
    fn picture(&mut self, ctx: &egui::Context, url: &str) -> Option<egui::TextureHandle> {
        use std::sync::mpsc::TryRecvError;
        let file = builds::picture_file(url);
        match self.outside.pictures.get(url) {
            Some(BuildPicture::Shown(t)) => return t.clone(),
            Some(BuildPicture::Fetching(rx)) => match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(250));
                    return None;
                }
                Ok(()) | Err(TryRecvError::Disconnected) => {}
            },
            None if !file.is_file() => {
                let (tx, rx) = channel();
                let (u, f, ctx) = (url.to_owned(), file.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = builds::fetch_picture(&u, &f);
                    let _ = tx.send(());
                    ctx.request_repaint();
                });
                self.outside.pictures.insert(url.to_owned(), BuildPicture::Fetching(rx));
                return None;
            }
            None => {}
        }
        let tex = image::ImageReader::open(&file)
            .ok()
            .and_then(|r| r.with_guessed_format().ok())
            .and_then(|r| r.decode().ok())
            .map(|img| {
                let img = img.thumbnail(128, 128).to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                ctx.load_texture(format!("build-{url}"), egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
            });
        self.outside.pictures.insert(url.to_owned(), BuildPicture::Shown(tex.clone()));
        tex
    }

    /// The version line of an outside build, and its branches and tags once
    /// looked up, with a search.
    fn build_versions(&mut self, ui: &mut egui::Ui, project: &'static builds::Project, url: &'static str) {
        let chosen = self.s.builds.get(project.id).map(|c| c.version.clone()).unwrap_or_default();
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.label("Version");
            ui.label(if chosen.is_empty() { "its default branch" } else { &chosen });
            if self.outside.asking.iter().any(|(id, _)| *id == project.id) {
                ui.spinner();
            } else {
                let label = if self.outside.versions.contains_key(project.id) { "Look again" } else { "Look up versions" };
                if ui.button(label).on_hover_text("Its branches and tags, from its host (git ls-remote).").clicked() {
                    self.outside_versions(ui.ctx(), project.id, url);
                }
            }
            if !chosen.is_empty() && ui.small_button("Default branch").clicked() {
                picked = Some(String::new());
            }
        });
        match self.outside.versions.get(project.id) {
            Some(Err(e)) => {
                ui.label(egui::RichText::new(e).weak());
            }
            Some(Ok((list, head))) => {
                let search = self.outside.search.entry(project.id).or_default();
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.add(egui::TextEdit::singleline(search).desired_width(220.0).hint_text("a branch or tag"));
                    ui.label(egui::RichText::new(format!("{} versions", list.len())).weak());
                });
                let needle = search.to_lowercase();
                egui::ScrollArea::vertical().id_salt(("outside-versions", project.id)).max_height(150.0).show(ui, |ui| {
                    for v in list.iter().filter(|v| needle.is_empty() || v.name.to_lowercase().contains(&needle)).take(300) {
                        let default = !v.tag && head.as_deref() == Some(v.name.as_str());
                        let text = format!("{}{}   {}", v.key(), if default { " (default)" } else { "" }, v.commit);
                        if ui.selectable_label(chosen == v.key(), text).clicked() {
                            picked = Some(v.key());
                        }
                    }
                });
            }
            None => {}
        }
        if let Some(key) = picked {
            self.s.builds.entry(project.id.into()).or_default().version = key;
            self.changed();
        }
    }

    /// The git the launcher found, else git on PATH.
    fn git(&self) -> String {
        self.programs.as_ref().and_then(|p| p.git.as_ref()).map_or_else(|| "git".to_owned(), |(g, _)| g.display().to_string())
    }

    /// Fetch (or fetch again) an outside build's source at `version`: shown
    /// with the warning first.
    fn outside_fetch(&mut self, project: &builds::Project, url: &str, dir: &Path, fetched: bool, version: &str) {
        let git = self.git();
        let mut runs: Vec<Vec<String>> = Vec::new();
        if fetched {
            runs.push(["-C", "source", "fetch", "--tags", "--force", "--prune", "origin"].map(str::to_owned).to_vec());
        } else {
            runs.push(["clone", "--no-checkout", url, "source"].map(str::to_owned).to_vec());
        }
        runs.push(["-C", "source", "checkout", "--detach", "--force", &builds::rev_of(version)].map(str::to_owned).to_vec());
        runs.push(["-C", "source", "submodule", "update", "--init", "--recursive"].map(str::to_owned).to_vec());
        let lines: Vec<String> = runs.iter().map(|a| format!("git {}", a.join(" "))).collect();
        let steps = runs
            .into_iter()
            .zip(&lines)
            .map(|(args, l)| (l.clone(), Work::Program { program: git.clone(), args, log: format!("outside-{}-fetch", project.id), alone: true }))
            .collect();
        let title = format!("{}: fetch", project.name);
        let plan = Plan { title: title.clone(), root: dir.to_path_buf(), steps, capture_dir: None };
        self.outside.pending = Some(Pending { what: format!("Download {}'s source from {url}", project.name), intro: "It runs, in order:", lines, act: Act::Run(plan) });
    }

    /// Build an outside build with its README's commands: shown with the
    /// warning first.
    fn outside_build(&mut self, project: &builds::Project, source: &Path) {
        let mut steps = Vec::new();
        let mut lines = Vec::new();
        for line in project.build {
            let Some((program, args)) = builds::program_line(line, source, None) else { continue };
            lines.push((*line).to_owned());
            steps.push(((*line).to_owned(), Work::Program { program, args, log: format!("outside-{}-build", project.id), alone: true }));
        }
        let plan = Plan { title: format!("{}: build", project.name), root: source.to_path_buf(), steps, capture_dir: None };
        self.outside.pending = Some(Pending { what: format!("Build {} in {}", project.name, source.display()), intro: "It runs, in order:", lines, act: Act::Run(plan) });
    }

    /// Start the chosen title with an outside build: shown with the warning
    /// first.
    fn outside_start(&mut self, project: &builds::Project, source: &Path, line: &str) {
        let game = self.outside.game.and_then(|i| self.s.titles.get(i)).and_then(|t| t.exe.clone().or_else(|| largest_program(&t.folder)));
        if line.contains("{game}") && game.is_none() {
            self.message = "Choose the title to start first (Title to start, in its details).".into();
            return;
        }
        let Some((program, args)) = builds::program_line(line, source, game.as_deref()) else { return };
        let shown = std::iter::once(program.clone()).chain(args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })).collect::<Vec<_>>().join(" ");
        let work = Work::Program { program, args, log: format!("outside-{}-start", project.id), alone: false };
        let plan = Plan { title: format!("{}: start", project.name), root: source.to_path_buf(), steps: vec![(shown.clone(), work)], capture_dir: None };
        self.outside.pending = Some(Pending { what: format!("Start a title with {}", project.name), intro: "It runs:", lines: vec![shown], act: Act::Run(plan) });
    }

    /// The warning over a waiting fetch, build or start, with what it runs;
    /// it runs only on Go ahead.
    fn outside_confirm(&mut self, ctx: &egui::Context) {
        let Some(Pending { what, intro, lines, .. }) = &self.outside.pending else { return };
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::new("outside-warning")).show(ctx, |ui| {
            ui.set_max_width(620.0);
            ui.heading(what);
            ui.add_space(4.0);
            ui.label(egui::RichText::new(builds::WARNING).strong().color(WARN));
            ui.add_space(4.0);
            ui.label(*intro);
            for l in lines {
                ui.monospace(l);
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Go ahead only with a project you trust. Its output shows in the Library's Build & tools box.").weak());
            ui.horizontal(|ui| {
                if ui.button("Go ahead").clicked() {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_none() && shown.should_close() {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                match self.outside.pending.take().map(|p| p.act) {
                    Some(Act::Run(plan)) => {
                        let _ = std::fs::create_dir_all(&plan.root);
                        self.message = format!("{}: the Library's Build & tools box shows it.", plan.title);
                        self.start(plan);
                    }
                    Some(Act::Open(page)) => open_page(&page),
                    None => {}
                }
            }
            Some(false) => self.outside.pending = None,
            None => {}
        }
    }

    /// Reads buildwatch.online's list on a thread of its own.
    fn outside_list(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(builds::fetch_buildwatch());
            ctx.request_repaint();
        });
        self.outside.listing = Some(rx);
    }

    /// Looks up an outside build's versions on a thread of its own.
    fn outside_versions(&mut self, ctx: &egui::Context, id: &'static str, url: &'static str) {
        let (tx, rx) = channel();
        let (ctx, git) = (ctx.clone(), self.git());
        std::thread::spawn(move || {
            let _ = tx.send(builds::list_versions(&git, url));
            ctx.request_repaint();
        });
        self.outside.asking.push((id, rx));
    }

    /// Takes in what the outside builds' looks found.
    fn outside_poll(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        if let Some(rx) = &self.outside.listing {
            match rx.try_recv() {
                Ok(r) => {
                    self.outside.listed = Some(r);
                    self.outside.listing = None;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(250)),
                Err(TryRecvError::Disconnected) => self.outside.listing = None,
            }
        }
        let mut done = Vec::new();
        for (n, (id, rx)) in self.outside.asking.iter().enumerate() {
            match rx.try_recv() {
                Ok(r) => {
                    self.outside.versions.insert(id, r);
                    done.push(n);
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(250)),
                Err(TryRecvError::Disconnected) => done.push(n),
            }
        }
        for n in done.into_iter().rev() {
            self.outside.asking.remove(n);
        }
    }

    /// Settings, General: the VIbe folder, the start-up mark, hidden titles.
    fn settings_general(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        egui::Grid::new("settings-general").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            ui.label("VIbe folder").on_hover_text("This source tree: the folder with .VIbe-root, Cargo.toml and target\\ in it.");
            ui.horizontal(|ui| {
                ui.label(self.s.root().map_or("not found".into(), |r| r.display().to_string()));
                if ui.button("Choose…").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    if settings::is_root(&p) {
                        self.translator = Some(switches::translator_switches(&p));
                        self.s.repo_root = Some(p);
                        changed = true;
                    } else {
                        self.message = format!("{} has no .VIbe-root in it: choose the VIbe folder itself.", p.display());
                    }
                }
            });
            ui.end_row();
            ui.label("Start-up mark")
                .on_hover_text("The VIbe mark in the middle of the game's picture for six seconds once its window shows; nothing else is covered.");
            let mut shown = !self.s.no_splash;
            if toggle(ui, &mut shown, "Show the VIbe mark over the game as it starts").changed() {
                self.s.no_splash = !shown;
                changed = true;
            }
            ui.end_row();
            ui.label("Hidden titles");
            ui.vertical(|ui| {
                let mut none = true;
                for t in self.s.titles.iter_mut().filter(|t| t.hidden) {
                    none = false;
                    if ui.button(format!("Show {}", t.name)).clicked() {
                        t.hidden = false;
                        changed = true;
                    }
                }
                if none {
                    ui.label(egui::RichText::new("none").weak());
                }
            });
            ui.end_row();
        });
        if changed {
            self.message.clear();
            self.changed();
        }
    }

    /// Settings, Storage and folders: Vibe-Data, the library's folders, the
    /// shader cache and save data.
    fn settings_storage(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        egui::Grid::new("settings-storage").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            ui.label("Vibe-Data").on_hover_text(
                "One folder for what VIbe and its games keep, made here with its folders and no files: Games (put titles here), \
                 Cache (shaders, pipelines, images), Saves, Captures, dump, replay, and Builds with a folder for each outside \
                 build, so theirs never mix with VIbe's. Making it never moves or deletes anything already there.",
            );
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    match &self.s.data_root {
                        Some(root) => {
                            ui.label(root.display().to_string());
                            found_label(ui, root.is_dir());
                        }
                        None => {
                            ui.label(egui::RichText::new("not made yet").weak());
                        }
                    }
                    let label = if self.s.data_root.is_some() { "Make again…" } else { "Make it…" };
                    if ui
                        .button(label)
                        .on_hover_text("Choose where: a folder named Vibe-Data, or the folder to make one in (a fast drive is best).")
                        .clicked()
                        && let Some(p) = rfd::FileDialog::new().pick_folder()
                    {
                        changed |= self.make_data_tree(&p);
                    }
                    if let Some(root) = self.s.data_root.clone().filter(|r| r.is_dir())
                        && ui.button("Open").clicked()
                    {
                        open(&root);
                    }
                });
                if self.s.data_root.is_some() {
                    ui.label(
                        egui::RichText::new("Folders made again where missing (\"Make again…\" on the same place); files are never touched.")
                            .weak(),
                    );
                }
            });
            ui.end_row();
            ui.label("Library folders");
            ui.vertical(|ui| {
                let mut remove = None;
                for (n, d) in self.s.library_dirs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(d.display().to_string());
                        if ui.small_button("Remove").clicked() {
                            remove = Some(n);
                        }
                    });
                }
                if let Some(n) = remove {
                    let gone = self.s.library_dirs.remove(n);
                    self.s.titles.retain(|t| !t.folder.starts_with(&gone));
                    self.selected = None;
                    self.editing = None;
                    changed = true;
                }
                if ui.button("Add a folder…").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    self.s.library_dirs.push(p);
                    self.s.rescan();
                    changed = true;
                }
            });
            ui.end_row();
            let data = self.s.data_root.clone();
            for (label, slot, about, inside) in [
                (
                    "Shader cache",
                    &mut self.s.cache_dir,
                    "VIbe_CACHE_DIR: translated shaders, pipelines and other derived data. Default: as VIbe.toml says, else %LOCALAPPDATA%\\VIbe\\cache.",
                    "Cache",
                ),
                (
                    "Save data",
                    &mut self.s.data_dir,
                    "VIbe_DATA_DIR: what titles save. Default: as VIbe.toml says, else %LOCALAPPDATA%\\VIbe\\data. Moving it starts \
                     the titles' saves afresh there: copy the old folder's contents over first to keep them.",
                    "Saves",
                ),
            ] {
                ui.label(label).on_hover_text(about);
                ui.horizontal(|ui| {
                    ui.label(slot.as_ref().map_or("as VIbe.toml says".into(), |p| p.display().to_string()));
                    if ui.button("Choose…").clicked()
                        && let Some(p) = rfd::FileDialog::new().pick_folder()
                    {
                        *slot = Some(p);
                        changed = true;
                    }
                    if let Some(there) = data.as_ref().map(|d| d.join(inside))
                        && slot.as_ref() != Some(&there)
                        && ui.button(format!("Use Vibe-Data\\{inside}")).clicked()
                    {
                        *slot = Some(there);
                        changed = true;
                    }
                    if slot.is_some() && ui.button("Default").clicked() {
                        *slot = None;
                        changed = true;
                    }
                });
                ui.end_row();
            }
        });
        if changed {
            self.changed();
        }
    }

    /// Makes the Vibe-Data tree at `picked` (or in it, when it is not itself
    /// named Vibe-Data), points the library and the paths not chosen yet at
    /// it, and says what it did. Whether settings changed.
    fn make_data_tree(&mut self, picked: &Path) -> bool {
        let root = settings::data_root_at(picked);
        let ids: Vec<String> = builds::catalog().iter().map(|p| p.id.to_owned()).collect();
        match settings::make_data_tree(&root, &ids) {
            Ok(made) => {
                let mut set = Vec::new();
                let games = root.join("Games");
                if !self.s.library_dirs.contains(&games) {
                    self.s.library_dirs.push(games);
                    self.s.rescan();
                    set.push("Games is a library folder");
                }
                if self.s.cache_dir.is_none() {
                    self.s.cache_dir = Some(root.join("Cache"));
                    set.push("the shader cache is Cache");
                }
                if self.s.data_dir.is_none() {
                    set.push("save data stays where it was (\"Use Vibe-Data\\Saves\" moves it)");
                }
                self.message = format!(
                    "{}: {made} folders made, no files.{}{}",
                    root.display(),
                    if set.is_empty() { "" } else { " " },
                    if set.is_empty() { String::new() } else { format!("{}.", set.join("; ")) }
                );
                self.s.data_root = Some(root);
                true
            }
            Err(e) => {
                self.message = format!("Vibe-Data not made: {e}");
                false
            }
        }
    }

    /// Settings, Downloads: NVIDIA's files and the programs VIbe needs.
    fn settings_downloads(&mut self, ui: &mut egui::Ui) {
        let (mut download, mut look_again) = (false, false);
        egui::Grid::new("settings-downloads").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            ui.label("NVIDIA files").on_hover_text(
                "DLSS and frame generation need NVIDIA's Streamline files (about 70 MB), which VIbe may not ship. Download runs \
                 scripts\\get-nvidia-sdks.ps1: it takes them from NVIDIA's own GitHub (github.com/NVIDIA-RTX/Streamline) into \
                 nvidia-sdk in the VIbe folder, with NVIDIA's licences beside them. The shared run options' folder is shown; a \
                 folder of your own is chosen there.",
            );
            ui.horizontal(|ui| {
                let root = self.s.root();
                let (dir, found) = switches::nvidia_dir(&self.s.launch, root.as_deref());
                ui.label(dir.display().to_string());
                if self.running(NVIDIA_JOB) {
                    ui.spinner();
                    ui.label(egui::RichText::new("downloading").weak());
                } else {
                    found_label(ui, found);
                    if !found && ui.add_enabled(root.is_some(), egui::Button::new("Download")).clicked() {
                        download = true;
                    }
                }
                if found && ui.button("Open").clicked() {
                    open(&dir);
                }
            });
            ui.end_row();
            ui.label("Programs VIbe needs").on_hover_text(
                "Not part of VIbe: Git (for updates, and to share the code) and Rust (to build VIbe and this launcher). \
                 Download page opens its maker's own page in the browser; Look again finds one installed since.",
            );
            ui.vertical(|ui| {
                match &self.programs {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(egui::RichText::new("looking").weak());
                        });
                    }
                    Some(p) => {
                        for (name, have, page) in [("Git", &p.git, update::GIT_PAGE), ("Rust", &p.cargo, update::RUST_PAGE)] {
                            ui.horizontal(|ui| {
                                ui.label(name);
                                found_label(ui, have.is_some());
                                match have {
                                    Some((_, version)) => {
                                        ui.label(egui::RichText::new(version).weak());
                                    }
                                    None => {
                                        if ui.button("Download page").on_hover_text(page).clicked() {
                                            open_page(page);
                                        }
                                    }
                                }
                            });
                        }
                    }
                }
                if ui.add_enabled(self.looking.is_none(), egui::Button::new("Look again")).clicked() {
                    look_again = true;
                }
            });
            ui.end_row();
        });
        if download {
            self.download_nvidia();
        }
        if look_again {
            self.look(ui.ctx(), false, true);
        }
    }

    /// The Updates section: what the last look at the repository found, its
    /// new commits, and Check now, Update and Restart.
    fn updates(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("VIbe's repository:");
            ui.label(egui::RichText::new(update::REPOSITORY).monospace());
            if ui.button("Open its page").clicked() {
                open_page(update::REPOSITORY);
            }
        });
        let Some(root) = self.s.root() else {
            ui.label("Choose the VIbe folder above first.");
            return;
        };
        let looking = self.looking.is_some();
        if looking {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Looking at the repository…");
            });
        } else if let Some(c) = &self.check {
            wrapped(ui, c.summary());
        } else {
            ui.label(egui::RichText::new("Not looked at yet: Check now does.").weak());
        }
        if let Some(Check::Known { news, .. }) = &self.check
            && !news.is_empty()
        {
            ui.collapsing(format!("The new commits ({})", news.len()), |ui| {
                for line in news {
                    ui.label(egui::RichText::new(line).monospace().small());
                }
            });
        }
        ui.add_space(6.0);
        let game = jobs::GAME.load(std::sync::atomic::Ordering::Relaxed);
        let busy = self.jobs.iter().any(Job::busy);
        let (mut check, mut update, mut restart) = (false, false, false);
        ui.horizontal(|ui| {
            check = ui.add_enabled(!looking, egui::Button::new("Check now")).clicked();
            let can = self.check.as_ref().is_some_and(Check::can_update) && self.updating.is_none() && !game;
            update = ui
                .add_enabled(can, egui::Button::new("Update"))
                .on_hover_text("git pull --ff-only, then the release build of VIbe. Your settings, titles and logs are outside the VIbe folder and stay.")
                .on_disabled_hover_text(if game {
                    "Close the game first: its program is built anew."
                } else if self.updating.is_some() {
                    "The update is running."
                } else {
                    "Nothing to take, or it cannot be taken as it is (see above)."
                })
                .clicked();
            if self.updated {
                restart = ui
                    .add_enabled(!busy, egui::Button::new("Restart the launcher"))
                    .on_hover_text("Closes the launcher and starts VIbe-Launcher.cmd, which builds the launcher anew and starts it.")
                    .on_disabled_hover_text("Wait for the jobs to finish, or stop them.")
                    .clicked();
            }
        });
        let mut on = !self.s.no_update_check;
        if toggle(ui, &mut on, "Check when the launcher starts").changed() {
            self.s.no_update_check = !on;
            self.changed();
        }
        ui.label(
            egui::RichText::new(
                "Git asks the remote of the branch checked out (git fetch): in a clone of VIbe's repository, that repository. \
                 The check at start never asks for a sign-in; Check now may. Commits of your own are never overwritten: \
                 Update only moves the folder forward when nothing has to be put together.",
            )
            .weak(),
        );
        if check {
            self.look(ui.ctx(), true, true);
        }
        if update {
            self.take_update(&root);
        }
        if restart {
            self.restart(ui.ctx(), &root);
        }
    }

    /// The status panel: three boxes of fixed size, one each for builds and
    /// tools, the shader warm-up, and the game. Each shows the newest job of
    /// its kind (a running one first).
    fn status(&mut self, ui: &mut egui::Ui) {
        let snaps: Vec<_> = self.jobs.iter().map(|j| (j.status(), j.snapshot())).collect();
        // The newest step of `kind` across the jobs, a running one first.
        let pick = |kind: Kind| -> Option<(usize, usize)> {
            let mut best = None;
            for (n, (_, (_, steps, _, _))) in snaps.iter().enumerate().rev() {
                for (k, st) in steps.iter().enumerate() {
                    if st.kind != kind {
                        continue;
                    }
                    if st.status == Status::Running {
                        return Some((n, k));
                    }
                    if best.is_none() {
                        best = Some((n, k));
                    }
                }
            }
            best
        };
        let boxes = [(Kind::Build, "Build & tools"), (Kind::Warm, "Shader warm-up"), (Kind::Game, "Game")];
        let picks: Vec<_> = boxes.iter().map(|(k, _)| pick(*k)).collect();
        let mut stop = None;
        let mut show_output = None;
        ui.columns(3, |cols| {
            for (c, ((kind, title), found)) in cols.iter_mut().zip(boxes.iter().zip(&picks)) {
                Self::card(c).show(c, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(150.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(*title).strong().size(16.0));
                        if *kind == Kind::Warm {
                            ui.label(egui::RichText::new(WARM_NOTE).small().weak());
                        }
                    });
                    let Some((n, k)) = *found else {
                        ui.label(egui::RichText::new("Nothing yet").weak());
                        return;
                    };
                    let (job_status, (job_title, steps, _, capture_dir)) = &snaps[n];
                    let step = &steps[k];
                    ui.label(egui::RichText::new(job_title).small().weak());
                    if *kind == Kind::Game {
                        game_badge(ui, step);
                    } else {
                        step_bar(ui, step);
                    }
                    ui.horizontal(|ui| {
                        if matches!(job_status, Status::Running | Status::Waiting) && ui.small_button("Stop").clicked() {
                            stop = Some(n);
                        }
                        if let Some(log) = &step.log
                            && ui.small_button("Log").on_hover_text(log.display().to_string()).clicked()
                        {
                            open(log);
                        }
                        if ui.small_button("Output").clicked() {
                            show_output = Some(n);
                        }
                        if *kind == Kind::Game
                            && let Some(dir) = capture_dir
                            && ui.small_button("Captures").on_hover_text(dir.display().to_string()).clicked()
                        {
                            open(dir);
                        }
                    });
                });
            }
        });
        if let Some(n) = stop {
            self.jobs[n].stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if show_output.is_some() {
            self.output = show_output;
        }
        // Finished jobs beyond the newest few are let go, so the list stays short.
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

    /// The Controls tab: profiles that turn a keyboard and mouse, or a
    /// controller, into the title's controller. A title's run options pick one.
    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new(
            "A profile is read by VIbe when a title starts with it (pick it in the title's run options). \
             Profiles are kept in %APPDATA%\\VIbe\\input; nothing goes online. (Ported from the older build's launcher.)",
        ).weak());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("New keyboard and mouse profile").clicked() {
                self.default_at = None;
                let name = unique_name(&self.profiles, "Keyboard and mouse");
                self.profiles.push(Profile::keyboard_mouse(&name));
                self.profile_at = Some(self.profiles.len() - 1);
                self.profile_was = name;
                self.profile_note.clear();
            }
            if ui.button("New controller profile").clicked() {
                self.default_at = None;
                let name = unique_name(&self.profiles, "Controller");
                self.profiles.push(Profile::controller(&name));
                self.profile_at = Some(self.profiles.len() - 1);
                self.profile_was = name;
                self.profile_note.clear();
            }
        });
        ui.add_space(6.0);
        ui.columns(2, |cols| {
            // The profiles, on the left.
            let ui = &mut cols[0];
            // The built-in layouts first: shown, not changed.
            for (k, d) in Profile::defaults().iter().enumerate() {
                let r = ui.selectable_label(self.default_at == Some(k), format!("🔒 {}", d.name));
                if r.on_hover_text("A built-in layout: its keys are locked. Duplicate it to change them.").clicked() {
                    self.default_at = Some(k);
                    self.profile_note.clear();
                }
            }
            ui.separator();
            if self.profiles.is_empty() {
                ui.label(egui::RichText::new("No profiles of your own yet.").weak());
            }
            for n in 0..self.profiles.len() {
                let label = format!("{}  ({})", self.profiles[n].name, self.profiles[n].kind.label());
                if ui.selectable_label(self.default_at.is_none() && self.profile_at == Some(n), label).clicked() {
                    self.profile_at = Some(n);
                    self.default_at = None;
                    self.profile_was = self.profiles[n].name.clone();
                    self.profile_note.clear();
                }
            }
            // The one chosen, on the right.
            let ui = &mut cols[1];
            if let Some(k) = self.default_at {
                let mut d = Profile::defaults_with(self.s.mouse_sensitivity)[k.min(1)].clone();
                egui::ScrollArea::vertical().id_salt("default-profile").show(ui, |ui| {
                    ui.label(egui::RichText::new("A built-in layout. Its keys and sticks are locked.").weak());
                    if d.kind == profiles::Kind::KeyboardMouse {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Mouse sensitivity").strong());
                            let mut s = d.mouse_sensitivity;
                            if ui.add(egui::Slider::new(&mut s, 0.1..=5.0).step_by(0.05)).changed() {
                                self.s.mouse_sensitivity = s;
                                self.dirty = true;
                            }
                            if ui.small_button("Reset").clicked() {
                                self.s.mouse_sensitivity = 0.0;
                                self.dirty = true;
                            }
                        });
                    }
                    if ui.button("Duplicate to change it").clicked() {
                        let mut copy = d.clone();
                        copy.name = unique_name(&self.profiles, if d.kind == profiles::Kind::KeyboardMouse { "Keyboard and mouse" } else { "Controller" });
                        self.profile_was = copy.name.clone();
                        self.profiles.push(copy);
                        self.profile_at = Some(self.profiles.len() - 1);
                        self.default_at = None;
                    }
                    ui.separator();
                    ui.add_enabled_ui(false, |ui| profile_ui(ui, &mut d));
                });
                return;
            }
            let Some(n) = self.profile_at.filter(|&n| n < self.profiles.len()) else {
                ui.label(egui::RichText::new("Choose a profile, or make one.").weak());
                return;
            };
            egui::ScrollArea::vertical().id_salt("profile-editor").show(ui, |ui| {
                profile_ui(ui, &mut self.profiles[n]);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        let saved = profiles::save(&self.profiles[n]);
                        self.profile_note = match &saved {
                            Ok(path) => format!("Saved to {}", path.display()),
                            Err(e) => format!("Not saved: {e}"),
                        };
                        if saved.is_ok() {
                            // A renamed profile: run options that chose it by its old name follow
                            // it, and its old file goes (the folder holds the profiles shown).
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
                    if ui.button("Duplicate").clicked() {
                        let mut copy = self.profiles[n].clone();
                        copy.name = unique_name(&self.profiles, &copy.name);
                        self.profile_was = copy.name.clone();
                        self.profiles.push(copy);
                        self.profile_at = Some(self.profiles.len() - 1);
                    }
                    if ui.button("Delete").clicked() {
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
                    ui.label(egui::RichText::new(&self.profile_note).weak());
                }
            });
        });
    }

    /// The output of the job whose Output button was pressed, in a window of its own.
    fn output_window(&mut self, ctx: &egui::Context) {
        let Some(n) = self.output.filter(|&n| n < self.jobs.len()) else {
            self.output = None;
            return;
        };
        let (title, _, tail, _) = self.jobs[n].snapshot();
        let mut open = true;
        egui::Window::new(format!("Output: {title}"))
            .id(egui::Id::new("job-output"))
            .open(&mut open)
            .default_size([760.0, 360.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                    for line in &tail {
                        ui.label(egui::RichText::new(line).monospace().small());
                    }
                });
            });
        if !open {
            self.output = None;
        }
    }
}

/// Beside the warm-up box's title.
const WARM_NOTE: &str =
    "(First time runs or changes to the translations may result in longer loading times, especially on lower end hardware.)";

/// The run options of `o` (a title's own, or the shared ones), then the test
/// switches. `salt` keeps the widgets of two such editors apart. True if
/// something changed; `download`: set when NVIDIA's files are to be downloaded.
/// `profiles`: the Controls profiles to choose from, each the name it is kept
/// by and how it is shown.
fn run_options_ui(
    ui: &mut egui::Ui,
    o: &mut LaunchOptions,
    root: Option<&Path>,
    salt: &str,
    download: &mut bool,
    profiles: &[(String, String)],
    heap: &mut crate::heap::Heap,
) -> bool {
    let mut changed = false;
    section(ui, "Graphics", ("sec-gfx", salt), true, |ui| {
    egui::Grid::new(("opts-gfx", salt)).num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Console profile").on_hover_text("The console the title is told it runs on: it picks its own resolution and memory budget from it.");
        changed |= choice(ui, ("console", salt), &mut o.console, &[Console::ModelX, Console::ModelS].map(|c| (c, c.label())));
        ui.end_row();
        ui.label("Picture").on_hover_text(
            "Model X profile only (VIbe play --res). 2560x1440 renders and shows 1440p; 1920x1080 renders 1080p and the title \
             upscales it to 1440p (faster); 3840x2160 is the title's own output. The Model S profile picks its own size.",
        );
        ui.add_enabled_ui(o.console == Console::ModelX, |ui| {
            changed |= choice(ui, ("picture", salt), &mut o.picture, &Picture::ALL.map(|m| (m, m.label())));
        });
        ui.end_row();
        ui.label("Window");
        changed |= choice(ui, ("window", salt), &mut o.window, &[WindowMode::Windowed, WindowMode::Fullscreen].map(|w| (w, w.label())));
        ui.end_row();
        ui.label("DLSS").on_hover_text(
            "NVIDIA's upscaling in place of the title's own (any RTX card), as VIbe play has it (Quality by default). \
             Needs NVIDIA's files; without them the title's own upscaling is used.",
        );
        changed |= choice(ui, ("dlss", salt), &mut o.dlss, &DlssMode::ALL.map(|m| (m, m.label())));
        ui.end_row();
        let dlss = o.dlss != DlssMode::Off;
        ui.label("DLSS model").on_hover_text("VIbe_DLSS_PRESET: which of NVIDIA's DLSS models runs (default: NVIDIA's choice).");
        ui.add_enabled_ui(dlss, |ui| {
            changed |= choice(ui, ("preset", salt), &mut o.dlss_preset, &DlssPreset::ALL.map(|p| (p, p.label())));
        });
        ui.end_row();
        ui.label("Frame generation").on_hover_text(
            "DLSS frame generation: frames shown for each rendered (RTX 40 or newer; 3x and more: RTX 50). Needs DLSS on. \
             Ready: made ready though off, so the F1 menu can turn it on during the run (as VIbe play does). It takes 1.5 to \
             2 GB of the card's memory, which the textures are left less of.",
        );
        ui.add_enabled_ui(dlss, |ui| {
            ui.horizontal(|ui| {
                changed |= choice(
                    ui,
                    ("framegen", salt),
                    &mut o.framegen,
                    &[(0u8, "Off"), (2, "2x"), (3, "3x"), (4, "4x"), (5, "5x"), (6, "6x (most)")],
                );
                if o.framegen < 2 {
                    changed |= toggle(ui, &mut o.framegen_ready, "ready (F1 turns it on)").changed();
                }
            });
        });
        ui.end_row();
        ui.label("Frame rate cap").on_hover_text("VIbe_FRAME_INTERVAL_US: frames a second at most (30: the title's own rate).");
        changed |= choice(ui, ("fps", salt), &mut o.fps, &[(1000u32, "None"), (120, "120"), (60, "60"), (30, "30 (the title's own)")]);
        ui.end_row();
        ui.label("Resolution scale (Experimental!)").on_hover_text(
            "VIbe_SCENE_SCALE: the size the scene is drawn at, as a share of the output's, in place of the DLSS mode's own \
             ratio (Quality draws 67 %). Lower is faster and softer. It moves in steps that keep the scene's width a \
             multiple of 128 pixels, as other widths leave black tiles on the ground. Needs DLSS on, and not DLAA: \
             without DLSS the title picks its own size (Picture).",
        );
        ui.add_enabled_ui(!matches!(o.dlss, DlssMode::Off | DlssMode::Dlaa), |ui| {
            ui.horizontal(|ui| {
                let mut own = o.scene_scale != 0;
                if toggle(ui, &mut own, "set").changed() {
                    o.scene_scale = if own { 67 } else { 0 };
                    changed = true;
                }
                if own {
                    changed |= ui.add(egui::Slider::new(&mut o.scene_scale, 35..=95).step_by(5.0).suffix(" %")).changed();
                    if let Some(scale) = switches::scene_scale(o) {
                        let width = (scale * switches::output_width(o) as f32).round() as u32;
                        ui.label(egui::RichText::new(format!("{width} wide ({:.0} %)", scale * 100.0)).weak());
                    }
                } else {
                    ui.label(egui::RichText::new("the DLSS mode's own").weak());
                }
            });
        });
        ui.end_row();
        ui.label("Texture Quality (Experimental!)").on_hover_text(
            "VIbe_GFX_TEXTURE_SIDE: the largest side the title's textures are kept at on the card. High 2048, Medium 1024, \
             Low 512; Epic keeps every level the title shows. Larger levels are not uploaded and take no card memory, so \
             this is the option that frees the most of it. Lettering, the map and textures the title copies on the card \
             stay whole. Not yet tried in a run.",
        );
        changed |= choice(ui, ("texq", salt), &mut o.texture_quality, &Quality::ALL.map(|q| (q, q.label())));
        ui.end_row();
        ui.label("Texture Filtering (Experimental!)").on_hover_text(
            "VIbe_GFX_ANISO: the most anisotropic filtering a texture is read with. High 8x, Medium 4x, Low none \
             (trilinear); Epic is the title's own, up to 16x. Lower blurs surfaces seen at a slant. Not yet tried in a run.",
        );
        changed |= choice(ui, ("texf", salt), &mut o.texture_filtering, &Quality::ALL.map(|q| (q, q.label())));
        ui.end_row();
        ui.label("Streaming budget").on_hover_text(
            "VIbe_STREAM_BUDGET_MB: the budget the title streams textures and buffers in, lowered from the console's so the \
             card's memory holds what it streams. The title then keeps fewer of its least important texture levels itself, \
             where today new textures are refused once the card is over its budget. Only lower: one at or above the title's \
             own leaves it. The log says the title's own budget, and once a minute what it streams (\"streamed memory:\"). \
             The retail build only.",
        );
        changed |= choice(
            ui,
            ("stream", salt),
            &mut o.stream_budget_mb,
            &[(0u32, "The title's own"), (4000, "4000 MB"), (3500, "3500 MB"), (3000, "3000 MB"), (2500, "2500 MB"), (2000, "2000 MB")],
        );
        ui.end_row();
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new("Options that are not built yet").id_salt(("gfx-later", salt)).default_open(false).show(ui, |ui| {
        ui.label(
            egui::RichText::new(
                "VIbe sees the title's drawing, not its settings. Each of these needs its part of the picture found first \
                 (a diagnostics capture and a run for each), so they are shown here and do nothing yet.",
            )
            .weak(),
        );
        egui::Grid::new(("gfx-later-grid", salt)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            for (name, kind, why) in LATER {
                ui.add_enabled(false, egui::Label::new(*name));
                ui.add_enabled(false, egui::Label::new(egui::RichText::new(format!("{kind}: {why}")).weak()));
                ui.end_row();
            }
        });
    });
    });
    section(ui, "Build and run", ("sec-build", salt), true, |ui| {
    egui::Grid::new(("opts-build", salt)).num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Starting switches").on_hover_text(
            "What every run starts from, before the options below, the test groups and your own lines. The tested base \
             (scripts\\play-base.ps1) estimates the light instead of running the title's ray \
             tracing. VIbe play's table runs the title's own ray tracing on the PC's (VIbe_BVH_BUILDER, VIbe_RT_NATIVE): \
             much heavier on the processor, and the F1 menu calls it slow and broken.",
        );
        changed |= choice(ui, ("base", salt), &mut o.base, &Base::ALL.map(|b| (b, b.label())));
        ui.end_row();
        ui.label("Build");
        ui.horizontal(|ui| {
            changed |= choice(ui, ("build", salt), &mut o.build, &[Build::Release, Build::Diag].map(|b| (b, b.label())));
            changed |= toggle(ui, &mut o.build_first, "build it first").changed();
        });
        ui.end_row();
        ui.label("NVIDIA shader heap (Experimental!)").on_hover_text(
            "NVIDIA cards only. The driver keeps every pipeline's compiled code in a heap of 512 MB, and a full heap can end a run \
             with the card removed. 1024 MB is for cards of 8 to 10 GB, 2048 MB for larger ones. This is a setting of the driver, \
             not of a run: it is written into a profile of the driver's for VIbe.exe (VIbe nv-profile), Windows asks for \
             permission, and it stays until changed here. It is no speed gain.",
        );
        ui.horizontal(|ui| {
            heap.poll();
            if let Some(root) = root {
                let exe = o.build.exe(root);
                heap.read_once(exe.clone());
                ui.add_enabled_ui(!heap.busy(), |ui| {
                    let mut ask = None;
                    if ui.selectable_label(!heap.busy() && heap.size.is_none(), "Driver's own (512 MB)").clicked() && heap.size.is_some() {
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
                if heap.busy() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
                ui.label(egui::RichText::new(&heap.text).weak());
            } else {
                ui.label(egui::RichText::new("Choose the VIbe folder first (Settings).").weak());
            }
        });
        ui.end_row();
        ui.label("Shader cache").on_hover_text(
            "Warm: VIbe shaders translates every shader of the title before the run, with the run's switches, so none is \
             translated mid-game. When needed: only when the build or the translator's switches changed since the last one.",
        );
        changed |= choice(
            ui,
            ("warm", salt),
            &mut o.warm,
            &[(WarmWhen::WhenChanged, "Warm when needed"), (WarmWhen::Always, "Always warm"), (WarmWhen::Never, "Never")],
        );
        ui.end_row();
        ui.label("NVIDIA files").on_hover_text(
            "The folder with NVIDIA's Streamline files (sl.interposer.dll and the DLSS files). By default where VIbe get-dlss \
             puts them (%LOCALAPPDATA%\\VIbe\\nvidia-sdk), else nvidia-sdk in the VIbe folder (Get-NVIDIA-DLSS.cmd, or \
             Download here).",
        );
        ui.horizontal(|ui| {
            let (shown, found) = switches::nvidia_dir(o, root);
            ui.label(shown.display().to_string());
            found_label(ui, found);
            if !found
                && ui
                    .add_enabled(root.is_some(), egui::Button::new("Download"))
                    .on_hover_text(
                        "From NVIDIA's own GitHub into nvidia-sdk in the VIbe folder (scripts\\get-nvidia-sdks.ps1), where Default \
                         looks. With a folder of your own chosen, press Default afterwards to use them.",
                    )
                    .clicked()
            {
                *download = true;
            }
            if ui.button("Choose…").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                o.nvidia_dir = Some(p);
                changed = true;
            }
            if o.nvidia_dir.is_some() && ui.button("Default").clicked() {
                o.nvidia_dir = None;
                changed = true;
            }
        });
        ui.end_row();
        ui.label("Controls profile").on_hover_text(
            "How your keyboard and mouse, or your controller, reach the title. The two marked (default) are built in: \
             the common keyboard and mouse layout, and the controller unchanged. Your own profiles (the Controls tab \
             makes them) follow, each after its kind. None: the controller as it is, and VIbe's own keyboard stand-in.",
        );
        egui::ComboBox::from_id_salt(("profile", salt))
            .selected_text(match profiles.iter().find(|(name, _)| *name == o.input_profile) {
                Some((_, label)) => label.clone(),
                None if o.input_profile.is_empty() => "None".to_owned(),
                None => format!("{} (not found)", o.input_profile),
            })
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut o.input_profile, String::new(), "None").changed();
                for (name, label) in profiles {
                    changed |= ui.selectable_value(&mut o.input_profile, name.clone(), label).changed();
                }
            });
        ui.end_row();
        ui.label("Stop after");
        ui.horizontal(|ui| {
            changed |= ui.add(egui::DragValue::new(&mut o.seconds).range(0..=7200).suffix(" s")).changed();
            ui.label(egui::RichText::new("0: when the game window is closed").weak());
        });
        ui.end_row();
        ui.label("Scripted presses");
        changed |= toggle(ui, &mut o.use_keys, "Use the title's scripted presses (VIbe_KEYS, set under Details)").changed();
        ui.end_row();
        let diag = o.build == Build::Diag;
        ui.label("Captures");
        ui.vertical(|ui| {
            ui.add_enabled_ui(diag, |ui| {
                changed |= toggle(ui, &mut o.capture, "Save captured frames (VIbe_CAPTURE, a folder beside the run's log)").changed();
                ui.add_enabled_ui(o.capture, |ui| {
                    changed |= toggle(ui, &mut o.capture_world, "With the world's frames (VIbe_CAPTURE_WORLD)").changed();
                    changed |= toggle(ui, &mut o.capture_targets, "With each captured frame's targets (VIbe_DUMP_TARGETS)")
                        .on_hover_text(
                            "For naming the passes of a frame: every texture the frame drew into is saved as a picture, beside the \
                             frame's list of operations, which says which program drew into which. In the game, F9 captures the \
                             frame after the next: walk to the scene first. Each capture stalls the game for a moment.",
                        )
                        .changed();
                });
            });
            if !diag {
                ui.label(egui::RichText::new("These need the diagnostics build.").weak());
            }
        });
        ui.end_row();
    });
    });
    section(ui, "Test switches", ("sec-test", salt), false, |ui| {
        changed |= test_switches_ui(ui, o, root);
    });
    changed
}

/// The graphics options that are not built yet: the name, what it will be,
/// and what it waits for.
const LATER: &[(&str, &str, &str)] = &[
    ("Shadow Maps", "Low to Epic", "the title's shadow maps made smaller; its shaders still expect the full size"),
    ("Screen Space Shadows", "on or off", "its pass is not named yet"),
    ("Volumetric cloud quality", "Low to Epic", "the clouds' pass and target are not named yet"),
    ("Fog", "on or off first", "the fog's passes are not named yet"),
    ("Water caustics", "on or off first", "its pass is not named yet"),
    ("Bloom", "on or off first", "its passes are not named yet"),
    ("Lightshaft quality", "on or off first", "its pass is not named yet"),
    ("Detail Textures", "Low to Epic", "told apart only by the programs that read them, not named yet"),
    ("Ground Textures", "Low to Epic", "told apart only by the programs that read them, not named yet"),
    ("Object Detail", "Low to Epic", "decided inside the title; today only the Console profile changes it"),
    ("Object View Distance", "Low to Epic", "decided inside the title; today only the Console profile changes it"),
];

/// A section of the run options that folds: its heading, then what `add`
/// draws.
fn section(ui: &mut egui::Ui, title: &str, id: impl std::hash::Hash, open: bool, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).size(18.0).strong()).id_salt(id).default_open(open).show(ui, |ui| {
        ui.add_space(4.0);
        add(ui);
        ui.add_space(8.0);
    });
}

/// The switch groups to tick, and one's own switches.
fn test_switches_ui(ui: &mut egui::Ui, o: &mut LaunchOptions, root: Option<&Path>) -> bool {
    ui.label(egui::RichText::new("Ticked groups go on top of the starting switches. Several can be on at once.").weak());
    let mut changed = false;
    for g in switches::GROUPS {
        let mut on = o.groups.contains(g.id);
        let label = if g.diag { format!("{} (diagnostics build)", g.label) } else { g.label.to_owned() };
        if toggle(ui, &mut on, &label).on_hover_text(g.about).changed() {
            if on {
                o.groups.insert(g.id.to_owned());
            } else {
                o.groups.remove(g.id);
            }
            changed = true;
        }
    }
    ui.label("Your own switches, one NAME=VALUE a line (an empty value turns one off; # starts a comment):");
    changed |= ui.add(egui::TextEdit::multiline(&mut o.custom).desired_rows(3).code_editor()).changed();
    if let Some(root) = root {
        let source = switches::base_source(root, o.base);
        let shown = source.strip_prefix(root).unwrap_or(&source).display().to_string();
        ui.collapsing(format!("The starting switches ({shown})"), |ui| {
            let base = switches::base(root, o.base);
            if base.is_empty() {
                ui.label(egui::RichText::new("Not found: is the VIbe folder right?").weak());
            }
            for (n, v) in base {
                ui.label(egui::RichText::new(format!("{n}={v}")).monospace().small());
            }
        });
    }
    changed
}

/// A setting with more than an on and an off: a dropdown of its choices.
/// True if the choice changed.
fn choice<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl std::hash::Hash, value: &mut T, options: &[(T, &str)]) -> bool {
    let shown = options.iter().find(|(v, _)| *v == *value).map_or("", |(_, l)| *l);
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (v, label) in options {
            changed |= ui.selectable_value(value, *v, *label).changed();
        }
    });
    changed
}

fn unique_name(all: &[Profile], base: &str) -> String {
    let taken = |n: &str| all.iter().any(|p| p.name == n);
    if !taken(base) {
        return base.to_owned();
    }
    (2..).map(|k| format!("{base} {k}")).find(|n| !taken(n)).unwrap_or_else(|| base.to_owned())
}

/// The editor of one Controls profile.
fn profile_ui(ui: &mut egui::Ui, p: &mut Profile) {
    egui::Grid::new("profile-head").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Name");
        let _ = ui.text_edit_singleline(&mut p.name);
        ui.end_row();
        ui.label("Reads");
        ui.label(p.kind.label());
        ui.end_row();
    });
    ui.add_space(6.0);
    match p.kind {
        profiles::Kind::KeyboardMouse => {
            ui.label(egui::RichText::new("Each controller input and the key or mouse button that presses it:").strong());
            egui::Grid::new("profile-keys").num_columns(2).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                for (target, key) in &mut p.keys {
                    let label = profiles::TARGETS.iter().find(|(t, _)| *t == target.as_str()).map_or(target.as_str(), |(_, l)| *l);
                    ui.label(label);
                    egui::ComboBox::from_id_salt(("key", target.as_str()))
                        .width(140.0)
                        .selected_text(if key.is_empty() { "none" } else { key.as_str() })
                        .show_ui(ui, |ui| {
                            let _ = ui.selectable_value(key, String::new(), "none");
                            for k in profiles::KEYS {
                                let _ = ui.selectable_value(key, (*k).to_owned(), *k);
                            }
                        });
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("The mouse's movement:").strong());
            egui::Grid::new("profile-mouse").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Moves");
                let _ = choice(ui, "mouse-to", &mut p.mouse, &MouseTo::ALL.map(|m| (m, m.label())));
                ui.end_row();
                ui.label("Sensitivity");
                let _ = ui.add(egui::Slider::new(&mut p.mouse_sensitivity, 0.1..=5.0).step_by(0.05));
                ui.end_row();
                ui.label("Invert up and down");
                let _ = toggle(ui, &mut p.mouse_invert_y, "");
                ui.end_row();
            });
        }
        profiles::Kind::Controller => {
            ui.label(egui::RichText::new("Each button and the button it acts as:").strong());
            egui::Grid::new("profile-buttons").num_columns(2).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                for (from, to) in &mut p.buttons {
                    let label = profiles::TARGETS.iter().find(|(t, _)| *t == from.as_str()).map_or(from.as_str(), |(_, l)| *l);
                    ui.label(label);
                    egui::ComboBox::from_id_salt(("button", from.as_str()))
                        .width(140.0)
                        .selected_text(profiles::TARGETS.iter().find(|(t, _)| *t == to.as_str()).map_or(to.as_str(), |(_, l)| *l))
                        .show_ui(ui, |ui| {
                            for b in profiles::BUTTONS {
                                let l = profiles::TARGETS.iter().find(|(t, _)| t == b).map_or(*b, |(_, l)| *l);
                                let _ = ui.selectable_value(to, (*b).to_owned(), l);
                            }
                        });
                    ui.end_row();
                }
            });
        }
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Sticks:").strong());
    egui::Grid::new("profile-sticks").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Left stick dead zone");
        let _ = ui.add(egui::Slider::new(&mut p.deadzone_left, 0.0..=0.5).step_by(0.01));
        ui.end_row();
        ui.label("Right stick dead zone");
        let _ = ui.add(egui::Slider::new(&mut p.deadzone_right, 0.0..=0.5).step_by(0.01));
        ui.end_row();
        ui.label("Invert the right stick's up and down");
        let _ = toggle(ui, &mut p.invert_right_y, "");
        ui.end_row();
        ui.label("Swap the sticks");
        let _ = toggle(ui, &mut p.swap_sticks, "");
        ui.end_row();
    });
}


/// The head of a page that takes the Library's place: a back arrow to the
/// Library, then the page's name. True when the arrow was pressed.
fn page_head(ui: &mut egui::Ui, title: &str) -> bool {
    let mut back = false;
    ui.horizontal(|ui| {
        let arrow = egui::Button::new(egui::RichText::new("←  Library").size(17.0).strong().color(egui::Color32::WHITE))
            .fill(BAR_RED)
            .min_size(egui::vec2(120.0, 36.0));
        back = ui.add(arrow).on_hover_text("Back to the Library").clicked();
        ui.add_space(10.0);
        ui.label(egui::RichText::new(title).size(24.0).strong());
    });
    ui.add_space(8.0);
    back
}

/// A page's tab: a large button, red when it is the one shown. True when
/// pressed.
fn page_tab(ui: &mut egui::Ui, chosen: bool, label: &str) -> bool {
    let text = egui::RichText::new(label).size(16.0).strong();
    let button = if chosen {
        egui::Button::new(text.color(egui::Color32::WHITE)).fill(egui::Color32::from_rgb(176, 32, 40))
    } else {
        egui::Button::new(text)
    };
    ui.add(button.min_size(egui::vec2(170.0, 36.0))).clicked()
}

/// The warning's colour.
const WARN: egui::Color32 = egui::Color32::from_rgb(240, 120, 100);

type Versions = Result<(Vec<builds::Version>, Option<String>), String>;

/// The Builds tab: what was looked up, and the step waiting on the
/// warning.
#[derive(Default)]
struct Outside {
    /// buildwatch.online's list once read, and a read under way.
    listed: Option<Result<Vec<builds::Listed>, String>>,
    listing: Option<Receiver<Result<Vec<builds::Listed>, String>>>,
    /// Each project's versions once looked up, the looks under way, and the
    /// searches.
    versions: HashMap<&'static str, Versions>,
    asking: Vec<(&'static str, Receiver<Versions>)>,
    search: HashMap<&'static str, String>,
    /// The library title a start gives the build.
    game: Option<usize>,
    /// The card whose details show beneath the grid.
    selected: Option<String>,
    /// The builds' pictures, by their links.
    pictures: HashMap<String, BuildPicture>,
    /// A download, build or start shown with the warning, until the user says.
    pending: Option<Pending>,
}

enum BuildPicture {
    Fetching(Receiver<()>),
    Shown(Option<egui::TextureHandle>),
}

/// A step for a build shown with the warning: what it is, how its lines are
/// introduced, the commands or the link, and what Go ahead does.
struct Pending {
    what: String,
    intro: &'static str,
    lines: Vec<String>,
    act: Act,
}

enum Act {
    Run(Plan),
    Open(String),
}

/// A build's card in the Builds tab: its least width, its height, and its
/// picture's side.
const CARD_W: f32 = 360.0;
const CARD_H: f32 = 104.0;
const PICTURE: f32 = 64.0;

/// The green square with a black arrow down that downloads a build; grey when
/// there is nothing to download.
fn download_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let fill = match (enabled, response.hovered()) {
        (false, _) => egui::Color32::from_gray(70),
        (true, true) => egui::Color32::from_rgb(96, 230, 122),
        (true, false) => egui::Color32::from_rgb(52, 198, 88),
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let (x, top, bottom) = (rect.center().x, rect.top(), rect.bottom());
    let ink = egui::Color32::BLACK;
    p.line_segment([egui::pos2(x, top + 10.0), egui::pos2(x, bottom - 20.0)], egui::Stroke::new(5.0_f32, ink));
    let head = vec![egui::pos2(x - 12.0, bottom - 24.0), egui::pos2(x + 12.0, bottom - 24.0), egui::pos2(x, bottom - 10.0)];
    p.add(egui::Shape::convex_polygon(head, ink, egui::Stroke::NONE));
    response
}

/// A group of the Settings tab: its title as a header that opens and shuts it
/// (`open`: at first), a line of what it holds, and its contents.
fn group(ui: &mut egui::Ui, title: &str, about: &str, open: bool, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).size(19.0).strong())
        .id_salt(("settings-group", title))
        .default_open(open)
        .show(ui, |ui| {
            ui.label(egui::RichText::new(about).weak());
            ui.add_space(6.0);
            add(ui);
            ui.add_space(8.0);
        });
    ui.separator();
}

/// One glass tab of the top bar, in a cell `cell` points wide: its lettering
/// in the middle (dimmed unless chosen or hovered), with the glass underline
/// beneath the chosen one.
fn glass_tab(ui: &mut egui::Ui, tex: &egui::TextureHandle, line: &egui::TextureHandle, chosen: bool, cell: f32) -> egui::Response {
    let size = egui::vec2(TAB_H * tex.size()[0] as f32 / tex.size()[1] as f32, TAB_H);
    let (whole, response) = ui.allocate_exact_size(egui::vec2(cell, TAB_H), egui::Sense::click());
    let rect = egui::Rect::from_center_size(whole.center(), size);
    if ui.is_rect_visible(rect) {
        let lit = if chosen {
            1.0
        } else if response.hovered() {
            0.9
        } else {
            0.78
        };
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, egui::Color32::from_white_alpha((255.0 * lit) as u8));
        if chosen {
            underline(ui, line, rect.shrink2(egui::vec2(rect.width() * 0.06, 0.0)), 1.0);
        } else if response.hovered() {
            underline(ui, line, rect.shrink2(egui::vec2(rect.width() * 0.12, 0.0)), 0.45);
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The part of the top bar's scene a bar of `size` points shows: its
/// middle across, its bottom up (the beach under the tabs); stretched where
/// the bar is larger than the scene.
fn banner_uv(size: egui::Vec2) -> egui::Rect {
    let across = (size.x / crate::banner::WIDTH).min(1.0);
    let up = (size.y / crate::banner::HEIGHT).min(1.0);
    egui::Rect::from_min_max(egui::pos2(0.5 - across / 2.0, 1.0 - up), egui::pos2(0.5 + across / 2.0, 1.0))
}

/// A soft violet light behind each of `rects` (the logo, the tabs' words),
/// as the city lights the palms from behind: the dark glass stands out
/// against it.
fn backlights(rects: &[egui::Rect]) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    let centre = egui::Color32::from_rgba_unmultiplied(176, 104, 255, 120);
    let rim = egui::Color32::from_rgba_unmultiplied(176, 104, 255, 0);
    const SIDES: u32 = 40;
    for r in rects {
        let first = mesh.vertices.len() as u32;
        mesh.colored_vertex(r.center(), centre);
        let (rx, ry) = (r.width() * 0.66 + 10.0, r.height() * 0.8 + 6.0);
        for k in 0..SIDES {
            let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(r.center() + egui::vec2(a.cos() * rx, a.sin() * ry), rim);
        }
        for k in 0..SIDES {
            mesh.add_triangle(first, first + 1 + k, first + 1 + (k + 1) % SIDES);
        }
    }
    egui::Shape::mesh(mesh)
}

/// Text that wraps at the window's edge. A grid lets its text run on past
/// the edge otherwise; its last column takes the width that is left.
fn wrapped(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(egui::Label::new(text).wrap())
}

/// The sharpened glass underline across the bottom of `over`, its height
/// kept in proportion to its width.
fn underline(ui: &egui::Ui, tex: &egui::TextureHandle, over: egui::Rect, alpha: f32) {
    let [w, h] = tex.size();
    let height = (over.width() * h as f32 / w as f32).clamp(4.0, 14.0);
    let rect = egui::Rect::from_center_size(egui::pos2(over.center().x, over.bottom() - height * 0.15), egui::vec2(over.width(), height));
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(tex.id(), rect, uv, egui::Color32::from_white_alpha((255.0 * alpha) as u8));
}

/// The game's state as an oval badge: green "Running"; red "Crash" with the
/// exit code beneath it; grey for waiting, closed or stopped.
fn game_badge(ui: &mut egui::Ui, step: &jobs::Step) {
    let grey = egui::Color32::from_rgb(90, 90, 100);
    let (text, fill) = match step.status {
        Status::Running => ("Running", GREEN),
        Status::Failed if step.exit_code.is_some() => ("Crash", RED),
        Status::Failed => ("Failed", RED),
        Status::Waiting => ("Waiting", grey),
        Status::Stopped => ("Stopped", grey),
        Status::Done => ("Closed", grey),
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(120.0, 30.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 15.0, fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(17.0), egui::Color32::WHITE);
    match (step.status, step.exit_code) {
        (Status::Failed, Some(code)) => {
            let code = code as u32;
            ui.label(egui::RichText::new(format!("{code:#010X}{}", crash_name(code))).color(RED).strong());
        }
        (Status::Failed, None) => {
            ui.label(egui::RichText::new(&step.progress.detail).color(RED).small());
        }
        (Status::Running | Status::Waiting, _) => {
            ui.label(egui::RichText::new(&step.progress.detail).small().weak());
        }
        _ => {}
    }
}

/// A plain name for the Windows exit codes a crash usually gives.
fn crash_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => " (access violation)",
        0xC000_001D => " (illegal instruction)",
        0xC000_00FD => " (stack overflow)",
        0xC000_0409 => " (stack buffer overrun)",
        0xC000_0374 => " (heap corruption)",
        0x887A_0005 => " (graphics device removed)",
        _ => "",
    }
}

/// One step: its name, its bar, and beneath the bar the percentage, the time
/// left and what it is doing.
fn step_bar(ui: &mut egui::Ui, step: &jobs::Step) {
    ui.label(egui::RichText::new(&step.name).small().strong());
    let running = step.status == Status::Running;
    let fraction = match step.status {
        Status::Done => 1.0,
        _ => step.progress.fraction.unwrap_or(0.0),
    };
    // A slim bar; the figures go beneath it in small type.
    let bar = egui::ProgressBar::new(fraction).desired_width(ui.available_width().min(560.0)).desired_height(9.0);
    let bar = if running && step.progress.fraction.is_none() { bar.animate(true) } else { bar };
    ui.add(bar);
    let mut under = Vec::new();
    match step.status {
        Status::Done => {
            under.push("100%".to_owned());
            if let (Some(a), Some(b)) = (step.started, step.ended) {
                under.push(format!("took {}", clock(b - a)));
            }
        }
        Status::Running => {
            under.push(step.progress.fraction.map_or("working".into(), |f| format!("{:.0}%", f * 100.0)));
            if let Some(e) = step.progress.eta {
                under.push(format!("about {} left", clock(e)));
            }
            if let Some(s) = step.started {
                under.push(format!("{} so far", clock(s.elapsed())));
            }
        }
        Status::Waiting => under.push("waiting".into()),
        Status::Failed => under.push("failed".into()),
        Status::Stopped => under.push("stopped".into()),
    }
    if !step.progress.detail.is_empty() {
        under.push(step.progress.detail.clone());
    }
    let text = egui::RichText::new(under.join("  ·  ")).small();
    ui.label(if step.status == Status::Failed { text.color(egui::Color32::from_rgb(230, 90, 80)) } else { text.weak() });
}

/// An on/off switch: green when on, red when off, its label beside it.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    ui.horizontal(|ui| {
        let size = egui::vec2(34.0, 18.0);
        let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        if ui.is_rect_visible(rect) {
            let t = ui.ctx().animate_bool_responsive(response.id, *on);
            let fill = if *on { GREEN } else { RED };
            let fill = if response.hovered() { fill.gamma_multiply(1.15) } else { fill };
            let fill = if ui.is_enabled() { fill } else { fill.gamma_multiply(0.45) };
            let radius = rect.height() / 2.0;
            ui.painter().rect_filled(rect, radius, fill);
            let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
            ui.painter().circle_filled(egui::pos2(x, rect.center().y), radius - 3.0, egui::Color32::WHITE);
        }
        if !label.is_empty() {
            let text = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
            if text.clicked() {
                *on = !*on;
                response.mark_changed();
            }
        }
        response
    })
    .inner
}

/// A red button with a gear drawn on it.
fn gear(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 26.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() { RED.gamma_multiply(1.2) } else { RED };
        let p = ui.painter();
        p.rect_filled(rect, 4.0, fill);
        let c = rect.center();
        let white = egui::Stroke::new(3.0_f32, egui::Color32::WHITE);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            let dir = egui::vec2(a.cos(), a.sin());
            p.line_segment([c + dir * 6.0, c + dir * 9.5], white);
        }
        p.circle_stroke(c, 5.5, egui::Stroke::new(2.5_f32, egui::Color32::WHITE));
        p.circle_filled(c, 2.0, fill);
    }
    response
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect::<String>().to_uppercase()
}

/// Opens a file or folder with what Windows uses for it.
fn open(path: &Path) {
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

/// A web page in the default browser.
fn open_page(url: &str) {
    let _ = std::process::Command::new("explorer").arg(url).spawn();
}

/// Green "found" or a dim "not found".
fn found_label(ui: &mut egui::Ui, found: bool) {
    ui.label(if found { egui::RichText::new("found").color(egui::Color32::from_rgb(110, 190, 120)) } else { egui::RichText::new("not found").weak() });
}

impl eframe::App for App {
    /// A run still going ends with the launcher: its log and its stop
    /// belong to this window.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let stops: Vec<_> = self.jobs.iter().map(|j| &j.stop).collect();
        crate::jobs::end_game(&stops);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.learn();
        self.looked();
        self.update_ended(ctx);
        // The lettering, drawn for this screen (again when its scale changes).
        if self.art.as_ref().is_none_or(|a| (a.ppp - ctx.pixels_per_point()).abs() > 0.01) {
            self.art = Some(Art::draw(ctx));
        }
        if self.banner.as_ref().is_none_or(|b| (b.0 - ctx.pixels_per_point()).abs() > 0.01) {
            let ppp = ctx.pixels_per_point();
            let c = crate::banner::coast(((crate::banner::WIDTH * ppp) as usize).min(4096));
            let image = egui::ColorImage::from_rgba_premultiplied([c.w, c.h], &c.premultiplied_rgba8());
            self.banner = Some((ppp, ctx.load_texture("banner", image, egui::TextureOptions::LINEAR)));
        }
        // Tight at the bottom: the tabs sit on the bar's edge.
        let bar = egui::Frame::default().fill(BAR_NIGHT).inner_margin(egui::Margin { left: 12, right: 12, top: 8, bottom: 0 });
        egui::TopBottomPanel::top("top").frame(bar).show(ctx, |ui| self.top(ui));
        // The Library: the jobs' progress pinned at its top, the titles beneath.
        // A title's settings or its mods take the Library's place while open.
        let page = self.tab == Tab::Library && (self.mods_of.is_some() || self.editing.is_some());
        if self.tab == Tab::Library && !page {
            egui::TopBottomPanel::top("status").resizable(false).exact_height(172.0).show(ctx, |ui| {
                ui.add_space(4.0);
                self.status(ui);
            });
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Library if self.mods_of.is_some() => self.mods_page(ctx, ui),
            Tab::Library if self.editing.is_some() => self.title_page(ctx, ui),
            Tab::Library => self.library(ctx, ui),
            Tab::Controls => self.controls(ui),
            Tab::Builds => self.builds_tab(ui),
            Tab::Settings => self.settings_page(ui),
        });
        self.output_window(ctx);
        // The start-up mark, once for each title started (it goes by itself).
        if let Some((started, pid)) = self.jobs.iter().filter_map(Job::game).max_by_key(|g| g.0)
            && self.splashed != Some(started)
        {
            self.splashed = Some(started);
            if started.elapsed() < crate::splash::WAIT {
                crate::splash::start(pid, !self.s.no_splash);
            }
        }
        if self.dirty && self.saved.elapsed() > Duration::from_millis(500) {
            self.s.save();
            self.dirty = false;
            self.saved = Instant::now();
        }
        // Bars move while something runs.
        if self.jobs.iter().any(|j| matches!(j.status(), Status::Running | Status::Waiting)) {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.dirty {
            ctx.request_repaint_after(Duration::from_millis(600));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.dirty {
            self.s.save();
        }
    }
}
