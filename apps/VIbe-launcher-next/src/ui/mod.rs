//! The launcher's window: a deep red bar with the obsidian VIbe mark and
//! its tabs (Library, News, Builds, Downloads, Mods, Tools, Settings). The Library shows the jobs' progress pinned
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

mod buildmgr;
mod downloads;
mod library;
mod modspage;
mod newspage;
mod updates;
mod settingspage;
mod setup;
mod shell;
mod title;
mod tools;
mod widgets;

use widgets::*;

/// The main tabs along the top.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Library,
    News,
    Builds,
    Downloads,
    Mods,
    Tools,
    Settings,
}

impl Tab {
    const ALL: [Tab; 7] = [Tab::Library, Tab::News, Tab::Builds, Tab::Downloads, Tab::Mods, Tab::Tools, Tab::Settings];
    fn label(self) -> &'static str {
        match self {
            Tab::Library => "Library",
            Tab::News => "News",
            Tab::Builds => "Build Manager",
            Tab::Downloads => "Download Manager",
            Tab::Mods => "Mods",
            Tab::Tools => "Tools",
            Tab::Settings => "Settings",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Tab::Library => Icon::Cartridge,
            Tab::News => Icon::News,
            Tab::Builds => Icon::Tools,
            Tab::Downloads => Icon::Download,
            Tab::Mods => Icon::Solder,
            Tab::Tools => Icon::Build,
            Tab::Settings => Icon::Gear,
        }
    }
}

/// The tabs of a title's options, as a game's menu has them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TitleTab {
    Graphics,
    Test,
    Keybinds,
    /// The title's mods: kept, turned on and off, fetched.
    Mods,
    Details,
}

impl TitleTab {
    const ALL: [TitleTab; 5] = [TitleTab::Graphics, TitleTab::Test, TitleTab::Keybinds, TitleTab::Mods, TitleTab::Details];
    fn label(self) -> &'static str {
        match self {
            TitleTab::Graphics => "Graphics",
            TitleTab::Test => "Build Options",
            TitleTab::Keybinds => "Keybinds",
            TitleTab::Mods => "Mods",
            TitleTab::Details => "Details",
        }
    }
}

/// The tabs of Settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum SettingsTab {
    Updates,
    Paths,
    Partitioning,
    Guides,
    Themes,
}

impl SettingsTab {
    const ALL: [SettingsTab; 5] = [SettingsTab::Updates, SettingsTab::Paths, SettingsTab::Partitioning, SettingsTab::Guides, SettingsTab::Themes];
    fn label(self) -> &'static str {
        match self {
            SettingsTab::Updates => "Updates",
            SettingsTab::Paths => "Paths",
            SettingsTab::Partitioning => "Partitioning",
            SettingsTab::Guides => "Setup Guides",
            SettingsTab::Themes => "Themes",
        }
    }
}

const GREEN: egui::Color32 = egui::Color32::from_rgb(40, 150, 64);
const RED: egui::Color32 = egui::Color32::from_rgb(190, 52, 52);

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
    /// The title whose options are open.
    editing: Option<usize>,
    dirty: bool,
    saved: Instant,
    message: String,
    /// The switch names the translator reads (its cache key), found in its source.
    translator: Option<BTreeSet<String>>,
    /// The VIbe mark, drawn for this screen's scale.
    mark: Option<(f32, egui::TextureHandle)>,
    title_tab: TitleTab,
    settings_tab: SettingsTab,
    /// The start of the game the start-up mark was last shown for.
    splashed: Option<Instant>,
    /// The programs VIbe needs but does not ship, once looked for.
    programs: Option<update::Programs>,
    /// What the last look at the repository found.
    check: Option<Check>,
    /// A look under way (`crate::update`), and whether it is a quiet one.
    looking: Option<(Receiver<update::Found>, bool)>,
    /// The update job, until it ends.
    updating: Option<Job>,
    /// New commits were taken: the launcher is built anew when started again.
    updated: bool,
    /// Keybinds: the profiles, the one being edited, and what came of the last save.
    profiles: Vec<Profile>,
    profile_at: Option<usize>,
    /// Keybinds: the built-in layout shown (locked), if one is, in place of a profile.
    default_at: Option<usize>,
    /// Mods: the title whose mods are shown, and the manager's state.
    mods_of: Option<usize>,
    mods: crate::mods::Manager,
    /// NVIDIA's shader heap, as the run options show it.
    heap: crate::heap::Heap,
    profile_note: String,
    profile_was: String,
    /// The Build Manager.
    outside: Outside,
    /// Controllers, and the device last used (for the hints along the bottom).
    pads: crate::pad::Pads,
    /// The PC's use over the last minutes, for the activity graph.
    monitor: crate::sysmon::Monitor,
    /// The wheel's position as drawn (it eases to the chosen title).
    wheel: f32,
    /// Each outside build's switches, read from its source once.
    build_switches: HashMap<String, Vec<String>>,
    /// `play --help` reads under way, by build id.
    help_reads: Vec<(String, Receiver<String>)>,
    /// What an export or a one-click download said last.
    dl_note: String,
    /// The activity dock is folded to its one line.
    dock_folded: bool,
    /// Show hidden titles on the wheel too.
    show_hidden: bool,
    /// Tools: the label typed for the next save backup, what the last one
    /// said, and the backup waiting on its delete being confirmed.
    backup_label: String,
    backup_note: String,
    confirm_delete: Option<PathBuf>,
    /// The Download Manager's list, once looked through, and a look under way.
    dl_items: Vec<downloads::Item>,
    dl_scan: Option<Receiver<Vec<downloads::Item>>>,
    dl_kind: downloads::Kind,
    /// Shut Down was pressed while something runs: asked first.
    closing: bool,
    /// The setup's state while it shows (first start).
    setup: Option<setup::Setup>,
    /// The window and the screen it is on (`shell`).
    window: shell::WindowFit,
    /// The News page: what was read, a read under way, and the cycling feed.
    news: newspage::NewsState,
    /// The note about shaders being made anew (the activity dock).
    shaders: ShaderNote,
    /// The launcher's and the layer's updates (`updates`).
    updates: updates::UpdateState,
}

/// When the activity dock says that shaders and pipelines are being made
/// anew: before a start whose build or translator switches changed since the
/// title's last warm-up (or with a new outside build), and for the first ten
/// minutes of that run.
#[derive(Default)]
struct ShaderNote {
    /// The last look at the chosen title: when, which, and why its next start
    /// makes shaders anew.
    looked: Option<(Instant, Option<usize>, Option<&'static str>)>,
    /// A start with such a change is under way: the note follows its game.
    armed: Option<&'static str>,
    /// The game that start made: when it started, and why.
    run: Option<(Instant, &'static str)>,
    /// Outside builds fetched or built since their last run, by id.
    changed_builds: BTreeSet<String>,
}

/// How long the note stays on after the game starts.
const SHADER_NOTE_FOR: Duration = Duration::from_secs(10 * 60);

/// The note, in the words the dock shows.
const SHADER_NOTE: &str =
    "Shaders, and first time pipeline creation may cause black screens, low frames, or stutter for the first 10 minutes of gameplay.";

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
            mark: None,
            title_tab: TitleTab::Graphics,
            settings_tab: SettingsTab::Paths,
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
            heap: crate::heap::Heap::default(),
            profile_note: String::new(),
            profile_was: String::new(),
            outside: Outside::default(),
            pads: crate::pad::Pads::new(),
            monitor: crate::sysmon::Monitor::start(),
            wheel: 0.0,
            build_switches: HashMap::new(),
            help_reads: Vec::new(),
            dl_note: String::new(),
            dock_folded: false,
            show_hidden: false,
            backup_label: String::new(),
            backup_note: String::new(),
            confirm_delete: None,
            dl_items: Vec::new(),
            dl_scan: None,
            dl_kind: downloads::Kind::Needed,
            closing: false,
            setup: None,
            window: shell::WindowFit::default(),
            news: newspage::NewsState::default(),
            shaders: ShaderNote::default(),
            updates: updates::UpdateState::default(),
        };
        // As the launcher starts, side by side: the news and buildwatch.online's
        // ranking are read (what was read last time shows at once meanwhile),
        // and the launcher's and the layer's updates are looked for. After
        // that, only Refresh and Check for updates read them again.
        app.news_from_cache();
        app.read_news(&cc.egui_ctx);
        app.profile_at = (!app.profiles.is_empty()).then_some(0);
        app.profile_was = app.profiles.first().map(|p| p.name.clone()).unwrap_or_default();
        if app.s.no_update_check {
            // Only the programs VIbe needs, which the Downloads tab shows.
            app.look(&cc.egui_ctx, false, false);
        } else {
            app.check_updates(&cc.egui_ctx, false);
        }
        if !app.s.installed {
            app.setup = Some(setup::Setup::new(&app.s));
        }
        if app.s.root().is_none() {
            app.tab = Tab::Settings;
            app.message = "Choose the VIbe folder (the one with .VIbe-root and target\\ in it) under Paths.".into();
        }
        app.selected = app.visible().first().copied();
        if let Some(&i) = app.visible().get(app.s.wheel_at) {
            app.selected = Some(i);
            app.wheel = app.s.wheel_at as f32;
        }
        // A page to open on, for checking the launcher's pages one by one.
        if let Ok(page) = std::env::var("VIbe_LAUNCHER_PAGE") {
            match page.as_str() {
                "builds" => app.tab = Tab::Builds,
                "news" => app.tab = Tab::News,
                "downloads" => app.tab = Tab::Downloads,
                "mods" => app.tab = Tab::Mods,
                "tools" => app.tab = Tab::Tools,
                "settings" => app.tab = Tab::Settings,
                "themes" => {
                    app.tab = Tab::Settings;
                    app.settings_tab = SettingsTab::Themes;
                }
                "options" => app.editing = app.selected,
                "keybinds" => {
                    app.editing = app.selected;
                    app.title_tab = TitleTab::Keybinds;
                }
                _ => {}
            }
        }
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
            let img = img.thumbnail(600, 800).to_rgba8();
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
        // A quiet look's updates are offered in the band at the top (`updates`).
        let _ = quiet;
        if let Some(c) = found.check {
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
            (Status::Done, _) => "The compatibility layer was updated and built anew.".into(),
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
        let sig_env = self.sig_env(&env);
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

    /// What a warm-up's signature is made of: the translator's switches (its
    /// cache key: only they decide whether a cache is still good) and which
    /// cache it is (a warm-up into one folder does nothing for runs that read
    /// another).
    fn sig_env(&self, env: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut sig_env: BTreeMap<String, String> = match &self.translator {
            Some(names) if !names.is_empty() => {
                env.iter().filter(|(n, _)| names.contains(*n)).map(|(n, v)| (n.clone(), v.clone())).collect()
            }
            _ => env.clone(),
        };
        if let Some(cache) = env.get("VIbe_CACHE_DIR") {
            sig_env.insert("VIbe_CACHE_DIR".into(), cache.clone());
        }
        sig_env
    }

    /// Why title `idx`'s next start makes shaders and pipelines anew, if it
    /// does: VIbe's build or the translator's switches changed since its last
    /// warm-up (or it never had one), or its outside build was fetched or
    /// built since its last run.
    fn shader_change(&self, idx: usize) -> Option<&'static str> {
        let t = self.s.titles.get(idx)?;
        if !t.engine.is_empty() {
            return self.shaders.changed_builds.contains(&t.engine).then_some("its build was fetched or built anew");
        }
        let root = self.s.root()?;
        let o = self.s.options_for(idx);
        let (env, _) = self.run_env(idx, &root, "", true);
        let now = switches::signature(&self.sig_env(&env), &o.build.exe(&root));
        match t.warm_signature {
            None => Some("the first start of this title with the launcher's shader cache"),
            Some(s) if s != now => Some("VIbe's build or the translator's switches changed since the last warm-up"),
            Some(_) => None,
        }
    }

    /// The dock's note, if it shows now, and why (for its hover text).
    fn shader_note_text(&self) -> Option<(String, &'static str)> {
        if let Some((started, why)) = self.shaders.run
            && started.elapsed() < SHADER_NOTE_FOR
            && jobs::GAME.load(std::sync::atomic::Ordering::Relaxed)
        {
            let left = SHADER_NOTE_FOR.saturating_sub(started.elapsed()).as_secs().div_ceil(60);
            return Some((format!("{SHADER_NOTE} (about {left} min left)"), why));
        }
        if jobs::GAME.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        let why = self.shaders.looked.and_then(|(_, at, why)| (at == self.selected).then_some(why).flatten())?;
        Some((format!("Next start: {SHADER_NOTE}"), why))
    }

    /// Looks again (every two seconds at most) whether the chosen title's
    /// next start makes shaders anew, and follows the game a start with such
    /// a change began.
    fn watch_shaders(&mut self) {
        if self.shaders.looked.is_none_or(|(when, at, _)| when.elapsed() > Duration::from_secs(2) || at != self.selected) {
            let why = self.selected.and_then(|i| self.shader_change(i));
            self.shaders.looked = Some((Instant::now(), self.selected, why));
        }
        if let Some(why) = self.shaders.armed
            && let Some((started, _)) = self.jobs.iter().filter_map(Job::game).max_by_key(|g| g.0)
            && started.elapsed() < Duration::from_secs(60)
            && self.shaders.run.is_none_or(|(s, _)| s != started)
        {
            self.shaders.run = Some((started, why));
            self.shaders.armed = None;
            // The note follows this run now; the build counts as run.
            if let Some(i) = self.selected
                && let Some(t) = self.s.titles.get(i)
                && !t.engine.is_empty()
            {
                self.shaders.changed_builds.remove(&t.engine);
            }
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
        if self.s.backup_on_launch {
            self.back_up_saves(idx, "Before a start");
        }
        if !self.s.titles[idx].engine.is_empty() {
            self.launch_outside(idx);
            return;
        }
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
        // Looked at before the warm-up in this start writes down the new signature.
        self.shaders.armed = self.shader_change(idx);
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
        // Under Nsight Graphics (Experimental!): its ngfx.exe must be installed.
        let nsight = if o.nsight == crate::nsight::Mode::Off {
            None
        } else {
            let Some(ngfx) = crate::nsight::find_ngfx() else {
                self.message = "Nsight is on in the run options, but Nsight Graphics was not found under \
                                Program Files\\NVIDIA Corporation: install it from NVIDIA, or turn Nsight off."
                    .into();
                return;
            };
            let out = crate::nsight::out_dir(self.s.data_root.as_deref(), o.nsight, &stamp);
            if let Err(e) = std::fs::create_dir_all(&out) {
                self.message = format!("The Nsight folder {} could not be made: {e}", out.display());
                return;
            }
            Some(crate::nsight::Run { mode: o.nsight, ngfx, arch: crate::nsight::architecture(), out })
        };
        let nsight_note = nsight.as_ref().map(|n| format!("{} under Nsight: press F11 in the game; it goes to {}", n.mode.label(), n.out.display()));
        let picture = if o.console == Console::ModelS { "its own size" } else { o.picture.arg() };
        steps.push((
            format!("{} ({}, {picture}, {})", t.name, o.console.label(), o.window.label()),
            Work::Run { exe: o.build.exe(&root), program, console: o.console.arg().into(), env, seconds: o.seconds, nsight },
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
        } else if let Some(note) = nsight_note {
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

    /// The job running title `i` (its run, or its build or warm-up before it), if one is.
    fn running_job(&self, i: usize) -> Option<usize> {
        let name = format!("Run: {}", self.s.titles.get(i)?.name);
        self.jobs.iter().rposition(|j| matches!(j.status(), Status::Running | Status::Waiting) && j.snapshot().0 == name)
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
        self.outside.pending = Some(Pending { what: format!("Download {}'s source from {url}", project.name), intro: "It runs, in order:", lines, act: Act::Run(plan), adds: None, trusts: None });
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
        self.outside.pending = Some(Pending { what: format!("Build {} in {}", project.name, source.display()), intro: "It runs, in order:", lines, act: Act::Run(plan), adds: None, trusts: None });
    }

    /// Start the chosen title with an outside build: shown with the warning
    /// first.
    fn launch_outside(&mut self, idx: usize) {
        let t = self.s.titles[idx].clone();
        let Some(project) = builds::catalog().iter().find(|p| p.id == t.engine) else {
            self.message = format!("{}'s build is no longer known to the launcher: choose another in its options.", t.name);
            return;
        };
        let Some(root) = self.s.data_root.clone() else {
            self.message = "Make Vibe-Data first (Settings, Paths).".into();
            return;
        };
        let source = builds::folder(&root, project.id).join("source");
        let choice = self.s.builds.get(project.id).cloned().unwrap_or_default();
        let line = if choice.run.is_empty() { project.run.to_owned() } else { choice.run.clone() };
        if line.trim().is_empty() {
            self.message = format!("{} has no start line yet: set it in the Build Manager (its page).", project.name);
            return;
        }
        let game = t.exe.clone().or_else(|| largest_program(&t.folder));
        if line.contains("{game}") && game.is_none() {
            self.message = format!("No program was found in {}.", t.folder.display());
            return;
        }
        let Some((program, mut args)) = builds::program_line(&line, &source, game.as_deref()) else { return };
        // The title's options for this build, as its files give them.
        let switches = self.build_switches.get(project.id).cloned().unwrap_or_else(|| crate::buildopts::env_switches(&source));
        let opts = crate::buildopts::options(&choice.help, &switches);
        let values = t.engine_opts.get(project.id).cloned().unwrap_or_default();
        let (more, env) = crate::buildopts::args(&opts, &values);
        args.extend(more);
        let shown = std::iter::once(program.clone()).chain(args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })).collect::<Vec<_>>().join(" ");
        let work = Work::OutsideRun { program, args, env, build: project.name.to_owned() };
        self.shaders.armed = self.shader_change(idx);
        let plan = Plan { title: format!("Run: {}", t.name), root: source, steps: vec![(shown.clone(), work)], capture_dir: None };
        if choice.trusted {
            self.start(plan);
        } else {
            self.outside.pending = Some(Pending {
                what: format!("Start {} with {}", t.name, project.name),
                intro: "It runs (asked once; later starts go straight ahead):",
                lines: vec![shown],
                act: Act::Run(plan),
                adds: None,
                trusts: Some(project.id.to_owned()),
            });
        }
    }

    /// The warning over a waiting fetch, build or start, with what it runs;
    /// it runs only on Go ahead.
    fn outside_confirm(&mut self, ctx: &egui::Context) {
        let t = self.theme();
        let Some(Pending { what, intro, lines, .. }) = &self.outside.pending else { return };
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::new("outside-warning"))
            .frame(egui::Frame::new().fill(t.panel).corner_radius(18.0).inner_margin(24.0))
            .show(ctx, |ui| {
                ui.set_max_width(640.0);
                ui.label(egui::RichText::new(what).size(22.0).strong().color(t.text));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Warning, WARN);
                    ui.label(egui::RichText::new(builds::WARNING).strong().color(WARN));
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(*intro).color(t.text));
                egui::Frame::new().fill(t.bg).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for l in lines {
                        ui.label(egui::RichText::new(l).monospace().color(t.text));
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Go ahead only with a project you trust. Its progress shows in the activity dock.").color(t.weak));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - 330.0) / 2.0).max(0.0));
                    let go = action(ui, t, Some(Icon::Check), "Go ahead", egui::vec2(160.0, 42.0), t.good);
                    if !ui.memory(|m| m.focused().is_some()) {
                        go.request_focus();
                    }
                    if go.clicked() {
                        answer = Some(true);
                    }
                    if action(ui, t, Some(Icon::Back), "Cancel", egui::vec2(160.0, 42.0), t.panel_hi).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if answer.is_none() && shown.should_close() {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                let Some(p) = self.outside.pending.take() else { return };
                if let Some(id) = &p.adds {
                    self.s.builds.entry(id.clone()).or_default().added = true;
                    self.dirty = true;
                }
                if let Some(id) = &p.trusts {
                    self.s.builds.entry(id.clone()).or_default().trusted = true;
                    self.dirty = true;
                }
                match p.act {
                    Act::Run(plan) => {
                        // A new source or build: its first run makes its shaders anew.
                        if let Some(name) = plan.title.strip_suffix(": fetch").or_else(|| plan.title.strip_suffix(": build"))
                            && let Some(p) = builds::catalog().iter().find(|p| p.name == name)
                        {
                            self.shaders.changed_builds.insert(p.id.to_owned());
                        }
                        let _ = std::fs::create_dir_all(&plan.root);
                        self.message = format!("{}: the activity dock shows its progress.", plan.title);
                        self.start(plan);
                    }
                    Act::Open(page) => open_page(&page),
                    Act::Note => {}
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




fn unique_name(all: &[Profile], base: &str) -> String {
    let taken = |n: &str| all.iter().any(|p| p.name == n);
    if !taken(base) {
        return base.to_owned();
    }
    (2..).map(|k| format!("{base} {k}")).find(|n| !taken(n)).unwrap_or_else(|| base.to_owned())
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
    /// Go ahead also adds this build to the launcher (its id).
    adds: Option<String>,
    /// Go ahead also lets this build's later starts go straight ahead.
    trusts: Option<String>,
}

enum Act {
    Run(Plan),
    Open(String),
    /// Steps to follow by hand: nothing runs.
    Note,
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


fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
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
        self.news_arrived(ctx);
        self.updates_arrived(ctx);
        self.watch_shaders();
        if self.setup.is_some() {
            self.setup_page(ctx);
        } else {
            self.shell(ctx);
        }
        self.output_window(ctx);
        self.outside_confirm(ctx);
        self.shut_down_ask(ctx);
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
        // Bars move while something runs; the graph every second.
        if self.jobs.iter().any(|j| matches!(j.status(), Status::Running | Status::Waiting)) {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.dirty {
            ctx.request_repaint_after(Duration::from_millis(600));
        } else {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.pad_input(ctx, raw_input);
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.dirty {
            self.s.save();
        }
    }
}
