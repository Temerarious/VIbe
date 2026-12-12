//! What the launcher remembers between sessions: paths, the library's titles
//! with the details the user gave them, and the last run options. Kept in
//! `%APPDATA%\VIbe\launcher.toml`, outside the repository, so nothing about
//! the user's titles ever lands in the project. The launcher's logs and
//! captures go to `%LOCALAPPDATA%\VIbe\launcher`, beside VIbe's own caches.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    /// The VIbe folder (the one with `.VIbe-root` and `target\` in it).
    pub repo_root: Option<PathBuf>,
    /// Folders whose sub-folders are titles.
    pub library_dirs: Vec<PathBuf>,
    /// Translated shaders and other derived data (`VIbe_CACHE_DIR`); none: as
    /// `VIbe.toml` says, else `%LOCALAPPDATA%\VIbe\cache`.
    pub cache_dir: Option<PathBuf>,
    /// What titles save (`VIbe_DATA_DIR`); none: as `VIbe.toml` says.
    pub data_dir: Option<PathBuf>,
    /// The Vibe-Data folder the launcher made (`make_data_tree`); none: not
    /// made yet.
    pub data_root: Option<PathBuf>,
    /// Gallery (large covers) instead of a list.
    pub gallery: bool,
    /// Grid (framed tiles, small covers) instead of a list; ahead of `gallery`.
    pub grid: bool,
    pub titles: Vec<TitleMeta>,
    pub launch: LaunchOptions,
    /// Build units seen in the last build of each kind, for the progress bar.
    pub build_units: BTreeMap<String, u32>,
    /// No start-up mark over a title's window (`crate::splash`); shown
    /// unless set.
    pub no_splash: bool,
    /// No look for updates when the launcher starts (`crate::update`); looked
    /// for unless set.
    pub no_update_check: bool,
    /// What the user chose for each outside build (`crate::builds`), by its id.
    #[serde(alias = "ports")]
    pub builds: BTreeMap<String, BuildChoice>,
    /// The built-in keyboard and mouse layout's mouse sensitivity; 0: its own (1).
    pub mouse_sensitivity: f32,
    /// Each title's mods (`crate::mods`), by the title's folder.
    pub mods: BTreeMap<String, crate::mods::TitleMods>,
    /// The launcher's look: an index into `crate::theme::THEMES`.
    pub theme: usize,
    /// Backgrounds stand still.
    pub still_background: bool,
    /// The VIbe folder the launcher made on its first start (with Vibe-Data
    /// in it); none: not made yet.
    pub home: Option<PathBuf>,
    /// The title the Library's wheel last stood on.
    pub wheel_at: usize,
    /// Each title's saves are backed up before it starts.
    pub backup_on_launch: bool,
    /// A window instead of the whole screen.
    pub windowed: bool,
    /// The setup (where the launcher is installed, the VIbe folder, VIbe's
    /// build) has been through once.
    pub installed: bool,
    /// Where the setup put the launcher's program.
    pub install_dir: Option<PathBuf>,
}

/// An outside build's version and start line, as the user set them.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct BuildChoice {
    /// `branch <name>` or `tag <name>`; empty: its default branch.
    pub version: String,
    /// The command that starts a title with it; empty: its README's.
    pub run: String,
    /// Added to the launcher (Build Manager's Add To Launcher): offered as a
    /// title's build.
    pub added: bool,
    /// Its program's `play --help`, once read: the options a title's
    /// settings show for it (`crate::buildopts`).
    pub help: String,
    /// Its start was allowed once with the warning shown: later starts go
    /// straight ahead.
    pub trusted: bool,
}

/// One title of the library and what the user set for it.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct TitleMeta {
    pub folder: PathBuf,
    pub name: String,
    pub notes: String,
    pub cover: Option<PathBuf>,
    /// The program to start; none: the largest one in the folder, as `VIbe
    /// play` picks it.
    pub exe: Option<PathBuf>,
    /// Scripted controller presses (`VIbe_KEYS`), e.g. `10:Enter,12.5:Enter`.
    pub keys: String,
    pub hidden: bool,
    /// The last shader warm-up: seconds taken, shaders found, and what it
    /// was made with.
    pub warm_seconds: Option<f64>,
    pub warm_total: Option<u64>,
    pub warm_signature: Option<u64>,
    /// This title's own run options; none: it uses the shared ones
    /// (`Settings::launch`).
    pub run: Option<LaunchOptions>,
    /// The build this title starts with: empty for VIbe, else an outside
    /// build's id (`crate::builds`).
    pub engine: String,
    /// This title's options for each outside build, by the build's id: an
    /// option's key (`--flag` or a switch's name) and its value.
    pub engine_opts: BTreeMap<String, BTreeMap<String, String>>,
}

/// The console the title is told it runs on (`VIbe run --console`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Console {
    #[default]
    ModelX,
    ModelS,
}

impl Console {
    pub fn arg(self) -> &'static str {
        match self {
            Console::ModelX => "model-x",
            Console::ModelS => "model-s",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Console::ModelX => "Model X profile",
            Console::ModelS => "Model S profile (faster, softer)",
        }
    }
}

/// The picture size on the Model X profile, as `VIbe play --res` names it
/// (the Model S profile has its own, 1280x720 inside).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Picture {
    #[default]
    Native1440,
    From1080To1440,
    Output4k,
}

impl Picture {
    pub const ALL: [Picture; 3] = [Picture::Native1440, Picture::From1080To1440, Picture::Output4k];
    /// `VIbe play --res`, and the F1 menu's `VIbe_MENU_RES`.
    pub fn arg(self) -> &'static str {
        match self {
            Picture::Native1440 => "1440",
            Picture::From1080To1440 => "1080to1440",
            Picture::Output4k => "4k",
        }
    }
    /// The switch this size sets, if any.
    pub fn env(self) -> Option<&'static str> {
        match self {
            Picture::Native1440 => Some("VIbe_NATIVE_1440P"),
            Picture::From1080To1440 => Some("VIbe_RENDER_1080P"),
            Picture::Output4k => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Picture::Native1440 => "2560x1440, native (as VIbe play)",
            Picture::From1080To1440 => "1920x1080, upscaled to 1440p by the title",
            Picture::Output4k => "3840x2160 (the title's own output)",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum WindowMode {
    #[default]
    Windowed,
    /// `VIbe_FULLSCREEN=1`: borderless, the monitor's size.
    Fullscreen,
}

impl WindowMode {
    pub fn label(self) -> &'static str {
        match self {
            WindowMode::Windowed => "Windowed",
            WindowMode::Fullscreen => "Fullscreen (borderless, whole screen)",
        }
    }
}

/// NVIDIA's DLSS in place of the title's own upscaling (`VIbe_DLSS`,
/// `VIbe_DLSS_MODE`); needs NVIDIA's files.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum DlssMode {
    Off,
    Dlaa,
    /// `VIbe play`'s own default.
    #[default]
    Quality,
    Balanced,
    Performance,
}

impl DlssMode {
    pub const ALL: [DlssMode; 5] = [DlssMode::Off, DlssMode::Dlaa, DlssMode::Quality, DlssMode::Balanced, DlssMode::Performance];
    /// `VIbe play --dlss`, `VIbe_DLSS_MODE` and the F1 menu's `VIbe_MENU_DLSS`.
    pub fn arg(self) -> &'static str {
        match self {
            DlssMode::Off => "off",
            DlssMode::Dlaa => "dlaa",
            DlssMode::Quality => "quality",
            DlssMode::Balanced => "balanced",
            DlssMode::Performance => "performance",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DlssMode::Off => "Off (the title's own)",
            DlssMode::Dlaa => "DLAA (full size)",
            DlssMode::Quality => "Quality (as VIbe play)",
            DlssMode::Balanced => "Balanced",
            DlssMode::Performance => "Performance",
        }
    }
}

/// A graphics option with four levels. Epic is the title's own picture:
/// nothing is taken away.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Quality {
    Low,
    Medium,
    High,
    #[default]
    Epic,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::Epic];
    pub fn label(self) -> &'static str {
        match self {
            Quality::Low => "Low",
            Quality::Medium => "Medium",
            Quality::High => "High",
            Quality::Epic => "Epic (the title's own)",
        }
    }
    /// Texture Quality: the largest side a texture is kept at
    /// (`VIbe_GFX_TEXTURE_SIDE`); none: every level.
    pub fn texture_side(self) -> Option<u32> {
        match self {
            Quality::Low => Some(512),
            Quality::Medium => Some(1024),
            Quality::High => Some(2048),
            Quality::Epic => None,
        }
    }
    /// Texture Filtering: the most anisotropy a sampler gets
    /// (`VIbe_GFX_ANISO`); none: the title's own.
    pub fn anisotropy(self) -> Option<u32> {
        match self {
            Quality::Low => Some(1),
            Quality::Medium => Some(4),
            Quality::High => Some(8),
            Quality::Epic => None,
        }
    }
}

/// The DLSS model (`VIbe_DLSS_PRESET`), as the F1 menu offers them.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum DlssPreset {
    #[default]
    Default,
    K,
    J,
    M,
    L,
}

impl DlssPreset {
    pub const ALL: [DlssPreset; 5] = [DlssPreset::Default, DlssPreset::K, DlssPreset::J, DlssPreset::M, DlssPreset::L];
    /// The switch's value; empty: not set.
    pub fn env(self) -> &'static str {
        match self {
            DlssPreset::Default => "",
            DlssPreset::K => "k",
            DlssPreset::J => "j",
            DlssPreset::M => "m",
            DlssPreset::L => "l",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DlssPreset::Default => "Default",
            DlssPreset::K => "K",
            DlssPreset::J => "J",
            DlssPreset::M => "M",
            DlssPreset::L => "L",
        }
    }
}

/// Which build of VIbe a run uses.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Build {
    /// The plain release build.
    #[default]
    Release,
    /// The diagnostics build (captures, the D3D12 debug layer and DRED).
    Diag,
}

impl Build {
    pub fn key(self) -> &'static str {
        match self {
            Build::Release => "release",
            Build::Diag => "diag",
        }
    }
    pub fn exe(self, root: &Path) -> PathBuf {
        root.join("target").join(self.key()).join("VIbe.exe")
    }
    /// As the README builds them (`--locked`: the lock file as shipped).
    pub fn cargo_args(self) -> Vec<&'static str> {
        match self {
            Build::Release => vec!["build", "--release", "--locked", "-p", "VIbe"],
            Build::Diag => vec!["build", "--profile", "diag", "--locked", "-p", "VIbe", "--features", "diagnostics"],
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Build::Release => "Release build",
            Build::Diag => "Diagnostics build",
        }
    }
}

/// The switches every run starts from, before the run options, the test
/// groups and one's own lines go on top (see `crate::switches::base`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Base {
    /// `scripts\play-base.ps1`'s: the tested base. Since 8 December 2026 it
    /// runs the title's own ray tracing too (`VIbe_ACTIVATE_RAYS`,
    /// `VIbe_RT_NATIVE`, `VIbe_RT_RESOLVE`), walked by the PC's ray queries,
    /// with the light estimates beside it.
    #[default]
    Tested,
    /// `VIbe play`'s table (`apps\VIbe\src\play.rs`): the title's ray tracing
    /// with VIbe's own structure builder (`VIbe_BVH_BUILDER`) as well, much
    /// heavier on the processor.
    Play,
}

impl Base {
    pub const ALL: [Base; 2] = [Base::Tested, Base::Play];
    pub fn label(self) -> &'static str {
        match self {
            Base::Tested => "Tested base: ray tracing on (play-base.ps1)",
            Base::Play => "VIbe play's table: ray tracing and structure builder (play.rs)",
        }
    }
}

/// When the shader cache is warmed before a run (`VIbe shaders`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum WarmWhen {
    /// When the build or the translator's switches changed since the last warm-up.
    #[default]
    WhenChanged,
    Always,
    Never,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct LaunchOptions {
    /// The switches the run starts from.
    pub base: Base,
    pub console: Console,
    pub picture: Picture,
    pub window: WindowMode,
    pub dlss: DlssMode,
    pub dlss_preset: DlssPreset,
    /// Resolution scale: the scene's size as a percentage of the output's,
    /// in place of the DLSS mode's own ratio (`VIbe_SCENE_SCALE`); 0: the
    /// mode's own. Only with DLSS on, and not DLAA.
    pub scene_scale: u8,
    /// Texture Quality (`VIbe_GFX_TEXTURE_SIDE`).
    pub texture_quality: Quality,
    /// Texture Filtering (`VIbe_GFX_ANISO`).
    pub texture_filtering: Quality,
    /// DLSS frame generation from the start: frames shown for each rendered
    /// (0: off; 2 to 6).
    pub framegen: u8,
    /// Frame generation made ready (the F1 menu can then turn it on), as
    /// `VIbe play` does unless `--no-framegen-ready`.
    pub framegen_ready: bool,
    /// Frames a second at most (1000: no cap; 30: the title's own rate).
    pub fps: u32,
    /// The title's streaming budget in MB, lowered to fit the card
    /// (`VIbe_STREAM_BUDGET_MB`); 0: the title's own.
    pub stream_budget_mb: u32,
    /// The folder with NVIDIA's files (`sl.interposer.dll`); none: where
    /// `VIbe get-dlss` puts them, else the repository's `nvidia-sdk`.
    pub nvidia_dir: Option<PathBuf>,
    pub build: Build,
    /// Build before the run.
    pub build_first: bool,
    pub warm: WarmWhen,
    /// Close the game after this many seconds; 0: when its window is closed.
    pub seconds: u32,
    /// Save the frames the diagnostics build captures, to a folder of the
    /// run's own (`VIbe_CAPTURE`).
    pub capture: bool,
    /// ... with the world's frames too (`VIbe_CAPTURE_WORLD`).
    pub capture_world: bool,
    /// ... and what each target of a captured frame holds
    /// (`VIbe_DUMP_TARGETS`): to name the passes of a frame taken with F9.
    pub capture_targets: bool,
    /// Use the title's scripted presses (`VIbe_KEYS`).
    pub use_keys: bool,
    /// Start the run under Nsight Graphics, F11 taking a GPU trace or a
    /// frame capture (`crate::nsight`). Experimental, off by default.
    pub nsight: crate::nsight::Mode,
    /// Test groups ticked (see `switches::GROUPS`).
    pub groups: BTreeSet<String>,
    /// Extra switches, one `NAME=VALUE` a line.
    pub custom: String,
    /// The Controls profile the title reads input through (its name); empty:
    /// none (`crate::profiles`).
    pub input_profile: String,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        LaunchOptions {
            base: Base::Tested,
            console: Console::ModelX,
            picture: Picture::Native1440,
            window: WindowMode::Windowed,
            dlss: DlssMode::Quality,
            dlss_preset: DlssPreset::Default,
            scene_scale: 0,
            texture_quality: Quality::Epic,
            texture_filtering: Quality::Epic,
            framegen: 0,
            framegen_ready: true,
            fps: 1000,
            stream_budget_mb: 0,
            nvidia_dir: None,
            build: Build::Release,
            build_first: false,
            warm: WarmWhen::WhenChanged,
            seconds: 0,
            capture: false,
            capture_world: false,
            capture_targets: false,
            use_keys: false,
            nsight: crate::nsight::Mode::Off,
            groups: BTreeSet::new(),
            custom: String::new(),
            input_profile: String::new(),
        }
    }
}

fn file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("VIbe").join("launcher-next.toml"))
}

/// `%LOCALAPPDATA%\VIbe`, where VIbe keeps its caches, saves and logs.
pub fn local_home() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("VIbe"))
}

/// Where the launcher's logs, captures and copied symbols go, outside the
/// repository: `%LOCALAPPDATA%\VIbe\launcher\runs`.
pub fn runs_dir() -> PathBuf {
    local_home().unwrap_or_else(std::env::temp_dir).join("launcher-next").join("runs")
}

impl Settings {
    pub fn load() -> Settings {
        file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = toml::to_string(self) {
            // Written beside and renamed, so a crash never leaves half a file.
            let tmp = f.with_extension("toml.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        }
    }

    /// The run options of title `i`: its own, else the shared ones.
    pub fn options_for(&self, i: usize) -> LaunchOptions {
        self.titles.get(i).and_then(|t| t.run.clone()).unwrap_or_else(|| self.launch.clone())
    }

    /// The repository: as set, else the one an installed copy came from,
    /// else the first folder above the launcher that holds `.VIbe-root`.
    pub fn root(&self) -> Option<PathBuf> {
        if let Some(r) = &self.repo_root {
            return Some(r.clone());
        }
        installed_root().or_else(|| {
            let exe = std::env::current_exe().ok()?;
            exe.ancestors().find(|d| is_root(d)).map(Path::to_path_buf)
        })
    }

    /// Looks through the library folders again: a sub-folder with a program
    /// in it is a title. Titles found before keep what the user set.
    pub fn rescan(&mut self) {
        let mut found = Vec::new();
        for dir in &self.library_dirs {
            // A library folder that is itself a title counts too.
            if !programs(dir).is_empty() {
                found.push(dir.clone());
            }
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() && !programs(&p).is_empty() {
                    found.push(p);
                }
            }
        }
        for folder in found {
            if !self.titles.iter().any(|t| t.folder == folder) {
                let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.titles.push(TitleMeta { folder, name, ..Default::default() });
            }
        }
        self.titles.sort_by_key(|t| t.name.to_lowercase());
    }
}

/// Where the launcher makes its own VIbe folder on its first start:
/// `%USERPROFILE%\VIbe` (Vibe-Data goes inside it).
pub fn default_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("VIbe"))
}

/// Where the setup installs the launcher by default:
/// `%LOCALAPPDATA%\Programs\VIbe Launcher`.
pub fn default_install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|h| PathBuf::from(h).join("Programs").join("VIbe Launcher"))
}

/// Whether `dir` is a VIbe folder.
pub fn is_root(dir: &Path) -> bool {
    dir.join(".VIbe-root").is_file()
}

/// The folders of a Vibe-Data tree, in it: titles, the shader cache and its
/// parts, saves, captures, dumps and replays, and `Builds` for outside builds.
pub const DATA_TREE: [&str; 15] = [
    "Games",
    "Cache",
    "Cache\\images",
    "Cache\\pipelines",
    "Cache\\shaders",
    "Saves",
    "Captures",
    "dump",
    "replay",
    "Builds",
    "Mods",
    "Downloads",
    "Downloads\\NVIDIA",
    "Downloads\\AMD",
    "Logs",
];

/// Where the Vibe-Data tree goes for a folder the user picked: the folder
/// itself when it is named Vibe-Data, else a Vibe-Data folder in it.
pub fn data_root_at(picked: &Path) -> PathBuf {
    if picked.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("Vibe-Data")) {
        picked.to_path_buf()
    } else {
        picked.join("Vibe-Data")
    }
}

/// Makes the Vibe-Data tree at `root`: its folders and a folder in `Builds`
/// for each outside build in `builds`, so theirs never mix with VIbe's. Only
/// folders: nothing already there is moved, changed or deleted. How many
/// folders were new.
pub fn make_data_tree(root: &Path, builds: &[String]) -> Result<usize, String> {
    let builds = builds.iter().map(|id| format!("Builds\\{id}"));
    let mut made = 0;
    for rel in DATA_TREE.iter().map(|s| s.to_string()).chain(builds) {
        let dir = root.join(&rel);
        if dir.is_dir() {
            continue;
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        made += 1;
    }
    if !root.is_dir() {
        return Err(format!("{} was not made", root.display()));
    }
    Ok(made)
}

/// An installed copy of the launcher keeps the VIbe folder it came from in
/// `VIbe-root.txt` beside it.
pub fn installed_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let text = std::fs::read_to_string(exe.parent()?.join("VIbe-root.txt")).ok()?;
    let root = PathBuf::from(text.trim().trim_end_matches(['\\', '/']));
    is_root(&root).then_some(root)
}

/// The programs directly in a folder.
pub fn programs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
        .collect();
    out.sort();
    out
}

/// The program a title starts with when none was chosen: the largest in its
/// folder, as `VIbe play` picks it.
pub fn largest_program(dir: &Path) -> Option<PathBuf> {
    programs(dir).into_iter().max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_written_are_read_back() {
        let mut s = Settings::default();
        s.titles.push(TitleMeta { name: "A title".into(), folder: "D:\\Games\\A".into(), ..Default::default() });
        s.launch.dlss = DlssMode::Balanced;
        s.launch.groups.insert("safe".into());
        let text = toml::to_string(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.titles[0].name, "A title");
        assert_eq!(back.launch.dlss, DlssMode::Balanced);
        assert!(back.launch.groups.contains("safe"));
        // An older file without the newer fields reads with their defaults.
        let old: Settings = toml::from_str("grid = true\n[launch]\nfps = 60\n").unwrap();
        assert!(old.grid && old.launch.fps == 60 && old.launch.framegen_ready && old.launch.dlss == DlssMode::Quality);
        assert_eq!(old.launch.stream_budget_mb, 0, "the title's own streaming budget");
    }
}
