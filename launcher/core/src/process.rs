use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use crate::{AppHandle, Emitter};

use crate::{
    bases,
    config::{self, Config, PlayStationInput},
    family::Family,
    local_base,
    settings::{self, DEFAULT, Values},
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Play,
    /// Making the program and the shaders (`local_base::setup`).
    Shaders,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Play => "Play",
            Self::Shaders => "Setup",
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    kind: Kind,
    active: bool,
    message: String,
    done: Option<u64>,
    total: Option<u64>,
    failed: bool,
    cancelled: bool,
    startup_error: Option<StartupError>,
}

#[derive(Serialize, Clone)]
pub struct Line {
    pub source: &'static str,
    pub text: String,
}

#[derive(Default)]
struct Active {
    kind: Option<Kind>,
    child: Option<Child>,
    /// With the child, those it started.
    family: Option<Family>,
    cancelled: bool,
}

#[derive(Clone, Default)]
pub struct Runner {
    active: Arc<Mutex<Active>>,
}

pub fn command(path: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

const RAW_MOUSE_THREAD: &str = "VIbe_MOUSE_RAW_THREAD";

// A manual uninstall can leave the backup and INI beside the restored
// loader. Only read contents when the two nonempty files are the same size.
fn different_loaders(game_dir: &Path) -> std::io::Result<bool> {
    let original = game_dir.join("amd_fidelityfx_loader_xbox_original.dll");
    let active = game_dir.join("amd_fidelityfx_loader_xbox.dll");
    let (a, b) = (original.metadata()?, active.metadata()?);
    if !a.is_file() || !b.is_file() || a.len() == 0 || b.len() == 0 {
        return Ok(false);
    }
    if a.len() != b.len() {
        return Ok(true);
    }
    let (mut original, mut active) = (File::open(original)?, File::open(active)?);
    let (mut left, mut right) = ([0; 8192], [0; 8192]);
    let mut remaining = a.len();
    while remaining > 0 {
        let n = remaining.min(left.len() as u64) as usize;
        original.read_exact(&mut left[..n])?;
        active.read_exact(&mut right[..n])?;
        if left[..n] != right[..n] {
            return Ok(true);
        }
        remaining -= n as u64;
    }
    Ok(false)
}

/// TrueKeys needs WM_INPUT on the game window (#250). Its INI can survive an
/// uninstall, and the original loader may have been renamed before the replacement
/// was installed. Require all three files before changing the Play child.
fn apply_truekeys_compat(child: &mut Command, game_dir: &Path) -> bool {
    if game_dir.as_os_str().is_empty() || !game_dir.join("truekeys.ini").is_file() || !different_loaders(game_dir).unwrap_or(false)
    {
        return false;
    }
    child.env(RAW_MOUSE_THREAD, "0");
    true
}

fn resolve_runtime_dir(root: &Path, game_dir: &Path, subdir: &str, marker: &str) -> Option<PathBuf> {
    [root.join(subdir), game_dir.join("bin").join(subdir)]
        .into_iter()
        .find(|dir| dir.join(marker).is_file())
}

fn overlay_theme_env(theme: &config::Theme) -> String {
    let mut parts = Vec::with_capacity(1 + theme.colors.len());
    parts.push(theme.preset.clone());
    for (key, value) in &theme.colors {
        parts.push(format!("{key}={value}"));
    }
    parts.join(";")
}

/// The title's packed data archive, by the hash of its name.
const PACKS: u64 = if cfg!(test) { crate::names::hash("test.rpf") } else { 0xeee3c26c8786d69b };

/// What follows `offset=` in a trace of a read of that archive.
fn packs_offset(fields: &str) -> Option<&str> {
    let (name, rest) = fields.strip_prefix("archive=\"")?.split_once("\" offset=")?;
    (crate::names::hash(name) == PACKS).then_some(rest)
}

const NATIVE_MODS_OVERRIDE: &str = "VIbe_NO_MODS";

/// What starts the title.
fn prepare_command(config: &Config, root: &Path) -> Result<Command> {
    let paths = &config.paths;
    let dir = bases::program_dir(root);
    ensure!(
        local_base::ready(&dir, &paths.game_dir),
        "VIbe is not set up yet. Click Set up. It takes about ten minutes, once."
    );
    let run = bases::run_dir(root);
    let exe = run.join(local_base::PROGRAM);
    if let Some(reason) = crate::cpu::incompatibility(&exe) {
        anyhow::bail!(reason);
    }
    let mut child = command(&exe);
    child
        .current_dir(&run)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    local_base::clear_env(&mut child);
    child.env("VIbe_LOG", "info");
    child.env("NO_COLOR", "1");

    config::validate_path("gameDir", &paths.game_dir)?;
    config::validate_path("cacheDir", &paths.cache_dir)?;

    let cache = bases::cache_dir(&paths.cache_dir);
    fs::create_dir_all(&cache).context("Creating the shader cache directory")?;
    child.env("VIbe_GAME_DIR", &paths.game_dir);
    child.env("VIbe_CACHE_DIR", &cache);

    // A moved game folder can leave a stale, automatically saved path (#311).
    // Only a missing file should fall back. Keep reporting invalid or inaccessible paths.
    let saved_bindings = !paths.bindings.as_os_str().is_empty()
        && paths
            .bindings
            .try_exists()
            .context("Checking the key bindings file (Settings -> Keybinds)")?;
    if saved_bindings {
        config::validate_path("bindings", &paths.bindings)
            .context("Key bindings file (Settings -> Keybinds)")?;
    }
    let data = config::data_dir(&settings::base_data_dir(&paths.data_dir))?;
    child.env("VIbe_DATA_DIR", data);
    // The profile the title starts under: the name it shows (`crate::profiles`).
    let gamertag = config.profile.name.trim();
    if !gamertag.is_empty() {
        child.env("VIbe_GAMERTAG", gamertag);
    }
    let dlss_dir = resolve_runtime_dir(root, &paths.game_dir, "dlss", "nvngx_dlss.dll")
        .unwrap_or_else(|| root.join("dlss"));
    let fsr_dir = resolve_runtime_dir(root, &paths.game_dir, "fsr", "amd_fidelityfx_loader_dx12.dll");
    let xess_dir = resolve_runtime_dir(root, &paths.game_dir, "xess", "libxess.dll");
    let streamline_dir =
        resolve_runtime_dir(root, &paths.game_dir, "streamline", "sl.interposer.dll");
    child.env("VIbe_DLSS_PATH", &dlss_dir);
    let bindings_file = if saved_bindings {
        Some(paths.bindings.clone())
    } else {
        let candidate = paths.game_dir.join("bindings.ini");
        if candidate.is_file() {
            Some(candidate)
        } else if crate::bindings::save(&candidate, crate::bindings::Bindings::default()).is_ok() {
            Some(candidate)
        } else {
            let fallback = paths.data_dir.join("bindings.ini");
            if fallback.is_file()
                || crate::bindings::save(&fallback, crate::bindings::Bindings::default()).is_ok()
            {
                Some(fallback)
            } else {
                None
            }
        }
    };
    if let Some(bindings) = bindings_file {
        child.env("VIbe_MNK_BINDINGS", bindings);
    }
    let theme_env = overlay_theme_env(&config.theme);
    child.env("VIbe_OVERLAY_THEME", theme_env);

    let launch = &config.launch;
    let saved_settings = settings::load(&paths.data_dir).unwrap_or_default();
    if launch.resolution != DEFAULT {
        child.env("VIbe_RESOLUTION", &launch.resolution);
    }
    if launch.dlss_preset != DEFAULT {
        child.env("VIbe_DLSS_PRESET", &launch.dlss_preset);
    }
    if launch.dlss_int8 != "off" {
        let dir = resolve_runtime_dir(root, &paths.game_dir, "dlss-int8", "dlssg_sm86.dll")
            .unwrap_or_else(|| root.join("dlss-int8"));
        child.env("VIbe_DLSS_INT8", &launch.dlss_int8);
        child.env("VIbe_DLSS_INT8_DIR", dir);
    }
    let owned = launch
        .owned_addons
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();
    if !owned.is_empty() {
        let joined = owned.join(",");
        child.env("VIbe_OWNED", joined);
    }

    let workers_str = launch.subrender_workers.to_string();
    child.env("VIbe_RT", "hardware");
    child.env("VIbe_SUBRENDER_WORKERS", workers_str);
    child.env("VIbe_PERF_OVERLAY", if launch.perf_overlay { "1" } else { "0" });
    child.env("VIbe_ULTRAWIDE", if launch.ultrawide { "1" } else { "0" });
    // Optional mods never block shader preparation or Play. A missing
    // custom folder is reported in Mods and can be cleared there.
    if launch.disable_native_mods {
        child.env(NATIVE_MODS_OVERRIDE, "1");
    } else if let Ok(Some(dir)) = crate::mods::extra_dir(config) {
        child.env("VIbe_MODS_DIR", dir);
    }
    if !launch.game_language.is_empty() && launch.game_language != "auto" {
        child.env("VIbe_GAME_LANGUAGE", &launch.game_language);
    }
    if !launch.allow_tearing {
        child.env("VIbe_NO_TEARING", "1");
    }
    if launch.weather_fix {
        child.env("VIbe_WEATHER_FIX", "1");
    }
    // GPU crash diagnostics: the engine's device-removed data (DRED) switch,
    // set only when on.
    if launch.gpu_crash_diagnostics {
        child.env("VIbe_D3D12_DRED", "1");
    }
    if launch.ds_input == PlayStationInput::Native {
        child.env("VIbe_DUALSENSE", "native");
    }
    // DualSense: left unset when on, so they turn on only while a PlayStation
    // pad is connected (`1` would force the PS5 rumble curve on Xbox pads too).
    if !launch.ds_triggers {
        child.env("VIbe_DS_TRIGGERS", "0");
    }
    if !launch.ds_haptics {
        child.env("VIbe_DS_HAPTICS", "0");
    }
    if matches!(launch.ds_trigger_strength.as_str(), "strong" | "medium" | "weak" | "off") {
        child.env("VIbe_DS_TRIGGER_STRENGTH", &launch.ds_trigger_strength);
    }
    if launch.ds_lightbar != "dynamic" && !launch.ds_lightbar.is_empty() {
        child.env("VIbe_DS_LIGHTBAR", &launch.ds_lightbar);
    }
    if let Some(cap) = launch.dstorage_cache_gb {
        let s = cap.to_string();
        child.env("VIbe_DSTORAGE_CACHE_GB", s);
    }

    if bases::method() == bases::Method::Translation {
        translation_env(&mut child, launch, &saved_settings, &dir, [&fsr_dir, &xess_dir, &streamline_dir]);
        child.arg("run").arg(config::title_exe(&paths.game_dir).unwrap_or_else(|| paths.game_dir.clone()));
        child.args(["--execute", "--console", &launch.console, "--"]);
        if launch.skip_intro {
            child.arg("-skipToIIS");
        }
        return Ok(child);
    }
    let runtimes = local_base::Runtimes { dlss: dlss_dir, streamline: streamline_dir, fsr: fsr_dir, xess: xess_dir };
    child.envs(local_base::play_env(config, &saved_settings, &runtimes));
    if launch.skip_intro {
        child.arg("-skipToIIS");
    }
    Ok(child)
}

/// What the Translation method's program is told besides what both are.
fn translation_env(child: &mut Command, launch: &config::LaunchOptions, saved: &Values, dir: &Path, [fsr, xess, streamline]: [&Option<PathBuf>; 3]) {
    // Without a size it would take the one the title saved, whatever the screen has.
    if launch.resolution == DEFAULT
        && let Some(size) = crate::hardware::screen_size().and_then(settings::size_for)
    {
        child.env("VIbe_RESOLUTION", size);
    }
    child.env("VIbe_SHADER_REPLACE", dir.join("shader-replace"));
    child.env("VIbe_LAZY_PIPELINES", "0");
    for (key, folder) in [("VIbe_FSR_PATH", fsr), ("VIbe_XESS_PATH", xess), ("VIbe_STREAMLINE_DIR", streamline)] {
        if let Some(folder) = folder {
            child.env(key, folder);
        }
    }
    let said = |key: &str| saved.get(key).map(String::as_str);
    if said("frame_generator") == Some("xess")
        && let Some(times) = said("frame_generation").and_then(|rate| rate.strip_suffix('x'))
    {
        child.env("VIbe_XESS_FG", times);
    }
    if launch.ds_input == PlayStationInput::Native {
        child.env("VIbe_DS_SDL", "0");
    }
}

fn progress(text: &str) -> Option<(u64, u64)> {
    let text = text.trim();
    // The Translation method's: "PROGRESS 12/400", "programs 12 translated of 400".
    let two = text.strip_prefix("PROGRESS ").and_then(|rest| rest.split_whitespace().next()?.split_once('/'));
    let two = two.or_else(|| text.strip_prefix("programs ")?.trim().split_once(" translated of "));
    if let Some((done, total)) = two {
        let (done, total): (u64, u64) = (done.parse().ok()?, total.split_whitespace().next()?.parse().ok()?);
        return (total > 0).then_some((done.min(total), total));
    }
    // "  1024 of 37977 programs (2%), about 9 minutes left".
    let (done, rest) = text.split_once(" of ")?;
    let (total, _) = rest.split_once(" programs (")?;
    let (done, total): (u64, u64) = (done.parse().ok()?, total.parse().ok()?);
    (total > 0).then_some((done.min(total), total))
}

/// The program's reason not to start, as it says it itself.
fn cannot_start(text: &str) -> Option<&str> {
    text.split_once("the game cannot start: ").map(|(_, why)| why.trim())
}

/// Reads up to the end of a line. A line that is written over itself (`\r`, a
/// program's count) ends there too if `counts`.
fn read_line(reader: &mut impl BufRead, bytes: &mut Vec<u8>, counts: bool) -> std::io::Result<usize> {
    if !counts {
        return reader.read_until(b'\n', bytes);
    }
    let mut read = 0;
    loop {
        let chunk = match reader.fill_buf() {
            Ok(chunk) => chunk,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let end = chunk.iter().position(|b| matches!(b, b'\n' | b'\r'));
        let taken = end.map_or(chunk.len(), |at| at + 1);
        bytes.extend_from_slice(&chunk[..taken]);
        reader.consume(taken);
        read += taken;
        if end.is_some() || taken == 0 {
            return Ok(read);
        }
    }
}

fn read_lines(stream: impl Read, source: &'static str, counts: bool, output: mpsc::Sender<Line>) {
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        match read_line(&mut reader, &mut bytes, counts) {
            Ok(0) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&bytes)
                    .trim_end_matches(['\n', '\r'])
                    .to_owned();
                if counts && text.is_empty() {
                    continue;
                }
                if output.send(Line { source, text }).is_err() {
                    break;
                }
            }
            Err(error) => {
                let _ = output.send(Line {
                    source,
                    text: format!("Reading process output: {error}"),
                });
                break;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum StartupError {
    Agility,
    GameBuild,
}

/// Evidence for #908 must arrive in order from the same child's stderr.
#[derive(PartialEq)]
enum SdkFailure {
    Host,
    Thrown,
    Xdxr,
}

fn packs_breakpoint(header: &str) -> bool {
    header
        .strip_prefix("vibe: unhandled exception 0x80000003 at vibe-image-")
        .and_then(|site| site.strip_suffix(".dll+0x4da6315"))
        .is_some_and(|hash| hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[derive(Default)]
struct Diagnostics {
    /// The most recent Rust panic. Earlier panics may have been caught.
    panic: Option<String>,
    /// The latest runtime fault header and any following title output.
    fault: Vec<String>,
    terminal: Option<StartupError>,
    sdk: Option<SdkFailure>,
    /// #927: receipt time, stderr line number and archive offset of the last two failures.
    packs: [Option<(Instant, u64, u64)>; 2],
    stderr_lines: u64,
    packs_breakpoint: Option<Instant>,
    /// Why the program did not start.
    cannot: Option<String>,
}

impl Diagnostics {
    fn observe(&mut self, line: &Line, lower: &str) {
        if let Some(why) = cannot_start(&line.text) {
            self.cannot = Some(why.to_owned());
        }
        if let Some(at) = lower.find("panicked at ") {
            self.panic = Some(line.text[at..].trim().to_owned());
        }
        let trimmed = lower.trim();
        if trimmed.starts_with("vibe: unhandled exception ")
            || trimmed.starts_with("vibe: host gpu failure:")
            || trimmed.starts_with("vibe: windows commit limit reached")
            || trimmed.starts_with("llvm error: out of memory")
        {
            // #908: the runtime can continue after device creation failed. Only
            // the matching throw in this child can tie a later fault to the SDK.
            self.sdk = (self.sdk == Some(SdkFailure::Host)
                && line.source == "stderr"
                && sdk_throw(trimmed))
            .then_some(SdkFailure::Thrown);
            // Consume the pair once, even on a different fault. Allow for the
            // first-chance stack (up to 40 frames plus registers and TLS).
            let [older, _] = std::mem::take(&mut self.packs);
            self.packs_breakpoint = (line.source == "stderr"
                && older.is_some_and(|(at, n, _)| {
                    at.elapsed() <= Duration::from_secs(2) && self.stderr_lines - n < 64
                })
                && packs_breakpoint(trimmed))
            .then(Instant::now);
            self.fault.clear();
            self.fault
                .push(line.text.trim().trim_start_matches("VIbe: ").to_owned());
        } else if !self.fault.is_empty()
            && self.fault.len() < 9
            && trimmed.starts_with("title said:")
        {
            if self.sdk == Some(SdkFailure::Thrown)
                && line.source == "stderr"
                && trimmed == "title said: d3d12 xdxr error:"
            {
                self.sdk = Some(SdkFailure::Xdxr);
            }
            self.fault.push(line.text.trim().to_owned());
        }

        if line.source != "stderr" || trimmed.is_empty() {
            return;
        }
        // A plain exit 1 must end with the diagnostic, not an earlier warning
        // or text quoted by the title. Tracing may prepend a UTC timestamp.
        let trace = trimmed
            .split_once(' ')
            .filter(|(stamp, _)| {
                stamp.ends_with('z') && stamp.starts_with(|c: char| c.is_ascii_digit())
            })
            .map_or(trimmed, |(_, rest)| rest.trim_start());
        if self.fault.is_empty() {
            self.observe_storage(trace);
        }
        self.terminal = if trace.starts_with(
            "error vibe_gpu::host: host device: no d3d12 device; command lists will not run error=",
        ) {
            self.sdk = (self.fault.is_empty() && trace.ends_with("(0x887e0003)"))
                .then_some(SdkFailure::Host);
            self.sdk.is_some().then_some(StartupError::Agility)
        } else {
            if trace.starts_with("info vibe_gpu::host: host device: d3d12 device made")
                || trimmed.starts_with("error:")
            {
                self.sdk = None;
            }
            match trimmed {
                "error: the d3d12 sdk version configuration of the host exe is invalid."
                | "error: the d3d12 sdk version configuration of the host exe is invalid. (0x887e0003)" => {
                    Some(StartupError::Agility)
                }
                "error: no table of the pieces' functions for this build (pieces): streamed buffers cannot be bound" => {
                    Some(StartupError::GameBuild)
                }
                _ => None,
            }
        };
    }

    fn observe_storage(&mut self, trace: &str) {
        self.stderr_lines += 1;
        // Only fail_with_read reports a terminal zlib failure. A retry can
        // succeed, and the request's free-form name is not the file identity.
        if let Some(reason) =
            trace.strip_prefix("warn vibe_hle::modules::dstorage: dstorage: request failed: ")
        {
            if let Some(offset) = reason
                .strip_prefix("zlib (")
                .and_then(|s| s.split_once(") options="))
                .and_then(|(_, fields)| packs_offset(fields.strip_prefix("0x1 ")?))
                .and_then(|fields| fields.strip_suffix(" hr=0x8007000d"))
                .and_then(|rest| rest.split_once(' '))
                .and_then(|(offset, _)| offset.parse::<u64>().ok())
            {
                self.packs = [
                    self.packs[1],
                    Some((Instant::now(), self.stderr_lines, offset)),
                ];
            } else {
                self.packs = [None; 2];
            }
        } else if let Some(fields) = trace
            .strip_prefix(
                "warn vibe_hle::modules::dstorage::inflate_cache: dstorage: retried archive read with zlib-rs ",
            )
            .and_then(packs_offset)
        {
            // Multiple streaming requests can be in flight for the same archive.
            if fields.ends_with(" recovered=true") {
                let offset = fields.split_once(' ').and_then(|(n, _)| n.parse::<u64>().ok());
                if offset.is_none() || self.packs.iter().flatten().any(|p| Some(p.2) == offset) {
                    self.packs = [None; 2];
                }
            }
        }
    }

    fn packs_hint(&self, kind: Kind, code: Option<i32>) -> Option<&'static str> {
        // The title can spend several seconds writing its crash report.
        if kind != Kind::Play
            || code.map(|c| c as u32) != Some(0x8000_0003)
            || self.packs_breakpoint?.elapsed() > Duration::from_secs(15)
        {
            return None;
        }
        let lower = self.fault.join("\n").to_ascii_lowercase();
        (!commit_failure(&lower) && !lower.contains("llvm error: out of memory"))
            .then_some("The game could not read a .rpf archive. Verify your game files and try again.")
    }

    fn startup_error(&self, kind: Kind, code: Option<i32>, tail: &str) -> Option<StartupError> {
        if self.panic.is_some() {
            return None;
        }
        match code.map(|raw| raw as u32) {
            Some(1) if tail.is_empty() => self
                .terminal
                .filter(|error| kind == Kind::Play || *error == StartupError::Agility),
            Some(0xE06D_7363) if kind == Kind::Play && self.sdk == Some(SdkFailure::Xdxr) => {
                let lower = tail.to_ascii_lowercase();
                (!commit_failure(&lower) && cpp_specific_hint(&lower).is_none())
                    .then_some(StartupError::Agility)
            }
            _ => None,
        }
    }
}

struct RunReport {
    exit: ExitStatus,
    /// What a step of a setup said last, if it failed.
    said: Vec<String>,
    pid: u32,
    started: u64,
    diagnostics: Diagnostics,
}

/// How a program is run.
#[derive(Clone, Copy, Default)]
struct How {
    minimize: bool,
    /// A step of the setup: what the launcher says meanwhile.
    step: Option<&'static str>,
}

struct Output {
    app: AppHandle,
    log: File,
    status: Status,
}

impl Output {
    fn message(&mut self, message: impl Into<String>) {
        self.status.message = message.into();
        let _ = self.app.emit("process-status", &self.status);
    }

    fn lines(&mut self, lines: &[Line]) {
        for line in lines {
            let _ = writeln!(self.log, "[{}] {}", line.source, line.text);
        }
        let _ = self.app.emit("process-log", lines);
    }

    fn note(&mut self, text: impl Into<String>) {
        self.lines(&[Line {
            source: "launcher",
            text: text.into(),
        }]);
    }
}

/// What an operation runs.
enum Work {
    /// The title.
    Program(Command),
    /// The setup, and the folder it is in.
    Setup(Vec<local_base::Step>, PathBuf),
}

impl Runner {
    pub fn busy(&self) -> bool {
        self.active.lock().unwrap().kind.is_some()
    }

    /// What is running, if anything.
    pub fn kind(&self) -> Option<Kind> {
        self.active.lock().unwrap().kind
    }

    pub fn stop(&self) -> Result<()> {
        let mut active = self.active.lock().unwrap();
        if active.kind.is_some() {
            active.cancelled = true;
            if let Some(family) = &active.family {
                family.end().context("Stopping VIbe.exe")?;
            }
            if let Some(child) = active.child.as_mut()
                && child.try_wait()?.is_none()
                && let Err(error) = child.kill()
                && child.try_wait()?.is_none()
            {
                return Err(error).context("Stopping VIbe.exe");
            }
        }
        Ok(())
    }

    pub fn start(
        &self,
        app: AppHandle,
        base: &Path,
        config: Config,
        kind: Kind,
        changes: Values,
    ) -> Result<()> {
        let mut active = self.active.lock().unwrap();
        ensure!(active.kind.is_none(), "An operation is already running");
        bases::choose(&config);
        config.validate()?;
        let root = bases::app_dir(&config)?;
        // A portable config may have been created on an RTX machine. Only
        // change this launch, preserving the saved choices for that PC.
        let mut config = config;
        let nvidia = crate::hardware::detect().vendor_id == Some(0x10de);
        if !nvidia {
            config.launch.dlss_int8 = "off".into();
            config.launch.dlss_preset = DEFAULT.into();
        }
        let dir = bases::program_dir(&root);
        let exe = bases::run_dir(&root).join(local_base::PROGRAM);
        let (mut copied, mut truekeys) = (0, false);
        let work = if kind == Kind::Shaders {
            Work::Setup(local_base::setup(&config, &root, &dir, &bases::cache_dir(&config.paths.cache_dir))?, dir.clone())
        } else {
            let mut play = prepare_command(&config, &root)?;
            truekeys = apply_truekeys_compat(&mut play, &config.paths.game_dir);
            copied = local_base::first_saves(&config.paths.data_dir)?;
            settings::save(&config.paths.data_dir, &changes)?;
            Work::Program(play)
        };
        let logs = base.join("logs");
        fs::create_dir_all(&logs)?;
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(logs.join("launcher.log"))?;
        let mut output = Output {
            app,
            log,
            status: Status {
                kind,
                active: true,
                message: String::new(),
                done: None,
                total: None,
                failed: false,
                cancelled: false,
                startup_error: None,
            },
        };
        *active = Active {
            kind: Some(kind),
            child: None,
            family: None,
            cancelled: false,
        };
        drop(active);
        let runner = self.clone();
        output.message(format!("Starting {}", kind.label()));
        thread::spawn(move || {
            output.note(format!(
                "{} • {}",
                kind.label(),
                exe.display()
            ));
            if copied > 0 {
                output.note(format!("Copied {copied} of your earlier saves. The originals stay as they are."));
            }
            if truekeys {
                output.note(
                    "TrueKeys files detected. Selected game-window mouse input for this launch (VIbe_MOUSE_RAW_THREAD=0).",
                );
            }
            let bindings = &config.paths.bindings;
            if kind == Kind::Play && !bindings.as_os_str().is_empty() && !bindings.exists() {
                output.note(format!(
                    "Saved key bindings file {} is missing. Using default bindings location.",
                    bindings.display()
                ));
            }
            let result = runner.run(work, &config, &mut output);
            if kind == Kind::Play && config.launch.auto_minimize {
                if let Some(window) = output.app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            let mut active = runner.active.lock().unwrap();
            output.status.active = false;
            output.status.cancelled = active.cancelled;
            let message = if active.cancelled {
                if kind == Kind::Play {
                    "Game stopped".into()
                } else {
                    "Operation canceled".into()
                }
            } else {
                match result {
                    Ok(report) if report.exit.success() && kind == Kind::Shaders => {
                        output.note("The program and the shaders made on this PC contain parts of your copy of the game. They are for this PC only: do not share them.");
                        "VIbe is set up. Click Play.".into()
                    }
                    Ok(report) if report.exit.success() => format!("{} finished", kind.label()),
                    Ok(report) if kind == Kind::Shaders => {
                        output.status.failed = true;
                        let why = if report.said.is_empty() {
                            diagnose_run(kind, report.exit.code(), None, "")
                        } else {
                            report.said.join(" ")
                        };
                        format!("VIbe could not be set up: {why} Start the setup again: it goes on from here.")
                    }
                    Ok(RunReport { diagnostics: Diagnostics { cannot: Some(why), .. }, .. }) => {
                        output.status.failed = true;
                        format!("VIbe cannot start: {why}.")
                    }
                    Ok(report) => {
                        output.status.failed = true;
                        let (message, startup_error) =
                            diagnose_exit(kind, &report, &settings::base_data_dir(&config.paths.data_dir));
                        output.status.startup_error = startup_error;
                        if let Some(hint) = report.diagnostics.packs_hint(kind, report.exit.code()) {
                            output.note(message);
                            hint.to_owned()
                        } else {
                            message
                        }
                    }
                    Err(error) => {
                        output.status.failed = true;
                        format!("{error:#}")
                    }
                }
            };
            output.note(&message);
            output.message(message);
            *active = Active::default();
        });
        Ok(())
    }

    fn run(&self, work: Work, config: &Config, output: &mut Output) -> Result<RunReport> {
        let (steps, dir) = match work {
            Work::Program(play) => {
                return self.execute(play, output, How { minimize: config.launch.auto_minimize, step: None });
            }
            Work::Setup(steps, dir) => (steps, dir),
        };
        let mut last = None;
        for step in steps {
            let mut command = step.command;
            command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let report = self.execute(command, output, How { minimize: false, step: Some(step.message) })?;
            if !report.exit.success() {
                return Ok(report);
            }
            last = Some(report);
        }
        local_base::finish(config, &dir)?;
        last.context("Nothing to set up")
    }

    fn execute(&self, mut command: Command, output: &mut Output, how: How) -> Result<RunReport> {
        let mut active = self.active.lock().unwrap();
        ensure!(!active.cancelled, "Operation canceled");
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut child = command.spawn().context("Starting VIbe.exe")?;
        let pid = child.id();
        let program = PathBuf::from(command.get_program());
        // It starts others of its kind, which belong to it.
        match Family::of(&child) {
            Ok(family) => active.family = Some(family),
            // Then only the first of them can be stopped.
            Err(error) => output.note(format!("Watching what {} starts: {error}", program.display())),
        }
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        active.child = Some(child);
        drop(active);

        if output.status.kind == Kind::Play {
            output.message("Game running");
            if how.minimize {
                if let Some(window) = output.app.get_webview_window("main") {
                    let _ = window.minimize();
                }
            }
        } else if let Some(step) = how.step {
            output.status.done = None;
            output.status.total = None;
            output.message(step);
        }
        let counts = how.step.is_some();
        let (send, receive) = mpsc::channel();
        let error_send = send.clone();
        thread::spawn(move || read_lines(stdout, "stdout", counts, send));
        thread::spawn(move || read_lines(stderr, "stderr", counts, error_send));
        let mut diagnostics = Diagnostics::default();
        let mut said = Vec::new();
        let mut exit = None;
        let mut disconnected = false;
        let mut exited_at = None;
        while exit.is_none() || !disconnected {
            let mut lines = Vec::new();
            match receive.recv_timeout(Duration::from_millis(60)) {
                Ok(line) => lines.push(line),
                Err(mpsc::RecvTimeoutError::Disconnected) => disconnected = true,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            for _ in 0..255 {
                match receive.try_recv() {
                    Ok(line) => lines.push(line),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            if counts {
                // A count for each percent is enough to read.
                let mut shown = output.status.done.zip(output.status.total).map(|(done, total)| done * 100 / total);
                lines.retain(|line| {
                    let now = progress(&line.text).map(|(done, total)| done * 100 / total);
                    let new = now.is_none() || now != shown;
                    if now.is_some() {
                        shown = now;
                    }
                    new
                });
                for line in lines.iter().filter(|line| line.source == "stderr" && !line.text.trim().is_empty()) {
                    said.push(line.text.trim().to_owned());
                    if said.len() > 4 {
                        said.remove(0);
                    }
                }
            }
            let mut update = None;
            for line in &lines {
                let lower = line.text.to_ascii_lowercase();
                diagnostics.observe(line, &lower);
                if output.status.kind == Kind::Shaders {
                    if let Some((done, total)) = progress(&line.text) {
                        output.status.done = Some(done);
                        output.status.total = Some(total);
                        update = Some(line.text.trim().to_owned());
                    }
                }
            }
            if !lines.is_empty() {
                output.lines(&lines);
            }
            if let Some(message) = update {
                output.message(message);
            }
            if exit.is_none() {
                exit = self
                    .active
                    .lock()
                    .unwrap()
                    .child
                    .as_mut()
                    .unwrap()
                    .try_wait()?;
                // One it started may go on in its place.
                if exit.is_some() && self.active.lock().unwrap().family.as_ref().is_some_and(|family| family.runs(&program)) {
                    exit = None;
                }
                if exit.is_some() {
                    exited_at = Some(Instant::now());
                }
            }
            if exited_at.is_some_and(|time| time.elapsed() > Duration::from_secs(1)) {
                break;
            }
            if disconnected && exit.is_none() {
                thread::sleep(Duration::from_millis(60));
            }
        }
        {
            let mut active = self.active.lock().unwrap();
            active.child = None;
            active.family = None;
        }
        Ok(RunReport {
            exit: exit.unwrap(),
            said,
            pid,
            started,
            diagnostics,
        })
    }
}

/// The loader appends one timestamped record per panic or fault. A stack alone
/// can exceed 24 lines, and the previous run can be just seconds old.
fn latest_crash_record(text: &str, pid: u32, started: u64) -> Option<&str> {
    text.rsplit("unix time ").find_map(|record| {
        let (header, body) = record.split_once('\n')?;
        let (time, process) = header.trim_end().split_once(", process ")?;
        (process.parse::<u32>().ok()? == pid && time.parse::<u64>().ok()? >= started)
            .then_some(body.trim())
    })
}

fn crash_tail(report: &RunReport, data_dir: &Path) -> String {
    // Prefer the child's own output. It survives a fault before the file was flushed.
    if !report.diagnostics.fault.is_empty() {
        return report.diagnostics.fault.join("\n");
    }
    let read = || {
        let mut file = File::open(data_dir.join(crate::title::id()).join("crashes.log")).ok()?;
        let start = file.metadata().ok()?.len().saturating_sub(64 * 1024);
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        latest_crash_record(&String::from_utf8_lossy(&bytes), report.pid, report.started).map(str::to_owned)
    };
    read().unwrap_or_default()
}

fn diagnose_exit(
    kind: Kind,
    report: &RunReport,
    data_dir: &Path,
) -> (String, Option<StartupError>) {
    let tail = crash_tail(report, data_dir);
    let code = report.exit.code();
    let diagnostics = &report.diagnostics;
    // Keep the original diagnosis in launcher.log even when the UI offers recovery.
    let message = diagnose_run(kind, code, diagnostics.panic.as_deref(), &tail);
    (message, diagnostics.startup_error(kind, code, &tail))
}

/// VIbe stopped on an internal error of its own (a Rust panic). Those also
/// end with 0xC0000409 (a panic on a thread that cannot unwind) or exit code
/// 101, which must not be reported as a VRAM, pagefile or GPU problem.
fn diagnose_panic(kind: Kind, code: Option<i32>, panic: &str) -> String {
    let code = code.map(|raw| format!(" ({:#010x})", raw as u32)).unwrap_or_default();
    let mut at: String = panic.chars().take(160).collect();
    if at.len() < panic.len() {
        at.push('…');
    }
    format!(
        "{} stopped on an internal VIbe error{code}: {at}. Update VIbe to the latest version; if it still happens, report it on GitHub with your logs (Console → Open Logs Folder).",
        kind.label()
    )
}

/// Match only the last unhandled exception header, never a caller or a
/// first-chance exception. The loader prints optional details after the site.
fn fault_site(lower: &str, code: u32) -> Option<(&str, u64)> {
    let header = lower.lines().rev().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("vibe: ")
            .unwrap_or(line)
            .strip_prefix("unhandled exception ")
    })?;
    let (reported, location) = header.split_once(" at ")?;
    if u32::from_str_radix(reported.strip_prefix("0x")?, 16).ok()? != code {
        return None;
    }
    let token = location.split_whitespace().next()?;
    let (module, offset) = token.rsplit_once("+0x")?;
    if token.len() > 120 || module.is_empty() || !offset.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some((module, u64::from_str_radix(offset, 16).ok()?))
}

fn commit_failure(lower: &str) -> bool {
    lower.contains("os error 1455")
        || lower.contains("paging file is too small")
        || lower.contains("windows commit limit reached")
}

fn diagnose_run(kind: Kind, code: Option<i32>, panic: Option<&str>, crash_tail: &str) -> String {
    let Some(raw) = code else {
        return format!("{} ended unexpectedly", kind.label());
    };
    let hex = raw as u32;
    let lower = crash_tail.to_ascii_lowercase();
    if matches!(hex, 0x887A_0005..=0x887A_0007) {
        return format!("GPU failure (0x{hex:08X}). Check the driver and see launcher.log for details.");
    }
    if commit_failure(&lower) {
        return "Windows ran out of virtual memory / pagefile (os error 1455): Your Windows commit limit was exhausted. Set Windows pagefile to System Managed in Setup (with 20+ GB free on your Windows drive), close heavy background apps, and restart Windows.".into();
    }
    if lower.contains("llvm error: out of memory") {
        return format!("{} stopped because LLVM ran out of memory (0x{hex:08X}). Close heavy apps and check the Windows pagefile.", kind.label());
    }
    // Mip and audio workers can recover from panics. A subsequent fault,
    // GPU failure or unrelated exit code takes precedence over that panic.
    if matches!(hex, 101 | 0xC000_0409) && !lower.contains("unhandled exception ") {
        if lower.contains("host gpu failure")
            || lower.contains("device removed")
            || ["0x887a0005", "0x887a0006", "0x887a0007"]
                .iter()
                .any(|code| lower.contains(code))
        {
            return format!("{} stopped after a reported GPU failure (exit 0x{hex:08X}). Check launcher.log for the device error.", kind.label());
        }
        if let Some(panic) = panic {
            return diagnose_panic(kind, code, panic);
        }
    }
    let site = fault_site(&lower, hex);
    let module = site.map_or("", |(name, _)| name);
    let game_offset = site.and_then(|(name, offset)| {
        (name.starts_with("vibe-image-") && name.ends_with(".dll")).then_some(offset)
    });
    match hex {
        0xC000_001D => {
            let location = site
                .map(|(name, offset)| format!(" at {name}+0x{offset:x}"))
                .unwrap_or_default();
            format!(
                "{} stopped on an illegal instruction (0xC000001D){location}. Include your CPU model and launcher.log in the report (Console → Open Logs Folder).",
                kind.label()
            )
        }
        0xC000_0005 if kind == Kind::Shaders => {
            "The setup crashed (0xC0000005). If it keeps crashing, set your Windows pagefile to System Managed and close other heavy apps.".into()
        }
        0xC000_0005 => {
            if matches!(game_offset, Some(0x2215c35 | 0x23cf683)) {
                "30-Second Hang Watchdog (0xC0000005): A game frame or shader/pipeline compile stalled for over 30s. Click Play again — compiled shaders are already saved. If it happens mid-game, close heavy background apps and check crashes.log.".into()
            } else if module == "amdxc64.dll" {
                "Crash (0xC0000005 in AMD shader compiler): Update your AMD Radeon driver, try Series S, and share launcher.log if the crash repeats.".into()
            } else if matches!(module, "nvwgf2umx.dll" | "sl.interposer.dll") {
                "Crash (0xC0000005 in NVIDIA / Frame Gen driver): Try turning off Frame Generation, and update your NVIDIA driver.".into()
            } else if game_offset.is_some() {
                "Crash (0xC0000005 inside game code): Check that your Windows pagefile is System Managed (at least 2x RAM) and verify your game .rpf files are not corrupted.".into()
            } else {
                "Crash (0xC0000005 access violation): Try turning off Frame Generation in Settings -> Upscaling, ensure Windows pagefile is System Managed, and check crashes.log in Open Logs Folder.".into()
            }
        }
        0xC000_0409 => {
            format!("{} stopped unexpectedly (0xC0000409). This code alone does not identify the cause. Check launcher.log for the last error (Console → Open Logs Folder).", kind.label())
        }
        0x8000_0003 => {
            if game_offset == Some(0x3e42541) {
                "Game Assertion (0x80000003): Missing .ttpf file in your game folder. Re-verify your game dump.".into()
            } else if matches!(game_offset, Some(0x2237178 | 0x2237320)) {
                "Game Assertion (0x80000003): Missing or corrupted .rpf archive. Ensure the title's executable is in the same folder as its other files.".into()
            } else if game_offset == Some(0x2219650) {
                "Game assertion at +0x2219650 (0x80000003). If you use Native/DLAA on Series S, try Quality or Performance. Otherwise check crashes.log for details.".into()
            } else if matches!(game_offset, Some(0x1ce6e13 | 0x29defb1)) {
                "Game Assertion (0x80000003): Corrupted or truncated .rpf archive in your game folder. Re-copy your game files.".into()
            } else if matches!(game_offset, Some(0x2215c35 | 0x23cf683)) {
                "30-Second Hang Watchdog (0x80000003): First-time shader/pipeline compile took over 30s. Simply click Play again — compiled shaders are already saved!".into()
            } else {
                "Game Assertion / Breakpoint (0x80000003): Check the title's crashes.log in the data folder for the +0x offset, or verify your game files.".into()
            }
        }
        0xE06D_7363 => diagnose_cpp_exception(kind, crash_tail),
        78 => {
            "Unsupported GPU (exit 78): Your GPU does not support DirectX 12 Hardware Ray Tracing (DXR), which the game requires (RTX 20-series / RX 6000-series or newer).".into()
        }
        _ => format!("{} ended with exit code {raw} ({hex:#010x})", kind.label()),
    }
}

/// An unhandled C++ exception (0xE06D7363): thrown by the game or by a graphics
/// component (driver, Streamline, frame generation). VIbe's crash line names
/// what was thrown; it is shown, with a hint for the causes it points to.
fn diagnose_cpp_exception(kind: Kind, crash_tail: &str) -> String {
    let lower = crash_tail.to_ascii_lowercase();
    let thrown = crash_tail
        .lines()
        .find(|l| l.contains("0xe06d7363") || l.contains("0xE06D7363"))
        .and_then(|l| l.split_once("(C++ "))
        .map(|(_, rest)| rest.trim_end_matches(')').trim_end_matches(" thrown").to_owned());
    let said = crash_tail
        .lines()
        .filter_map(|l| l.trim().strip_prefix("title said:"))
        .map(str::trim)
        .find(|l| !l.is_empty());
    let mut message = format!(
        "{} stopped on an error the game or a graphics component did not handle (0xE06D7363)",
        kind.label()
    );
    if let Some(said) = said {
        let said: String = said.chars().take(140).collect();
        message.push_str(&format!(": the game said \"{said}\""));
    } else if let Some(thrown) = thrown {
        message.push_str(&format!(" ({thrown})"));
    }
    message.push_str(". ");
    let hint = if let Some(hint) = cpp_specific_hint(&lower) {
        hint
    } else if lower.lines().next().is_some_and(sdk_throw) {
        "Direct3D 12 reported an invalid SDK configuration (0x887E0003). Check the Agility SDK in Runtimes."
    } else {
        "Update your GPU driver, try with Frame Generation off, and click Play again. If it keeps happening, report it on GitHub with your logs (Console -> Open Logs Folder)."
    };
    message.push_str(hint);
    message
}

fn sdk_throw(line: &str) -> bool {
    let header = line.strip_prefix("vibe: ").unwrap_or(line);
    header.starts_with("unhandled exception 0xe06d7363 at ")
        && header.ends_with(" (c++ .j = 0x887e0003 thrown)")
}

fn cpp_specific_hint(lower: &str) -> Option<&'static str> {
    if lower.contains("887a0005") || lower.contains("887a0006") || lower.contains("887a0007") {
        Some(
            "The GPU driver reset: update your graphics driver, use Series S on 8 GB cards, and close browsers and overlays.",
        )
    } else if lower.contains("8007000e")
        || lower.contains("bad_alloc")
        || lower.contains("out of memory")
    {
        Some(
            "Windows ran out of memory: set your pagefile to System Managed and close other heavy apps.",
        )
    } else if lower.contains("sl.") || lower.contains("nvngx") {
        Some(
            "It came from DLSS / Frame Generation: turn off Frame Generation and update your NVIDIA driver.",
        )
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "2026-12-12T10:41:33.655710Z ERROR VIbe_gpu::host: host device: no D3D12 device; command lists will not run error=Fehler (0x887E0003)";
    const SDK: &str = "Error: The D3D12 SDK version configuration of the host exe is invalid.";
    const PIECES: &str = "Error: no table of the pieces' functions for this build (pieces): streamed buffers cannot be bound";
    const THROW: &str = "VIbe: unhandled exception 0xe06d7363 at KERNELBASE.dll+0xc56ca (C++ .J = 0x887e0003 thrown)";
    const XDXR: &str = "  title said: D3D12 XDXR Error:";
    const CPP: i32 = 0xE06D_7363_u32 as i32;

    fn diagnostics(stderr: &[&str]) -> Diagnostics {
        let mut diagnostics = Diagnostics::default();
        let (send, receive) = mpsc::channel();
        read_lines(stderr.join("\r\n").as_bytes(), "stderr", false, send);
        for line in receive {
            diagnostics.observe(&line, &line.text.to_ascii_lowercase());
        }
        diagnostics
    }

    fn recovery(kind: Kind, code: i32, stderr: &[&str]) -> Option<StartupError> {
        let d = diagnostics(stderr);
        d.startup_error(kind, Some(code), &d.fault.join("\n"))
    }

    const PACKS_FAILURE: &str = "2026-12-12T12:06:13.169408Z  WARN VIbe_hle::modules::dstorage: dstorage: request failed: zlib (invalid stored block lengths) options=0x1 archive=\"test.rpf\" offset=4166680592 source_size=426 read=426 destination_size=672 intermediate_size=0 tag=0 name=\"\" hr=0x8007000d";
    const RETRY: &str = "WARN VIbe_hle::modules::dstorage::inflate_cache: dstorage: retried archive read with zlib-rs archive=\"test.rpf\" offset=4166680592 requested=426 read=426 trailer_read=0 digest=abcd changed=false written=672 recovered=true";
    const BREAK: &str = "VIbe: unhandled exception 0x80000003 at VIbe-image-b99f876b74d4a77f.dll+0x4da6315";
    const BREAK_EXIT: Option<i32> = Some(0x8000_0003_u32 as i32);

    #[test]
    fn packs_hint_requires_terminal_file_failures_before_the_game_breakpoint() {
        let other = PACKS_FAILURE.replace("4166680592", "4166681024");
        let first = BREAK.replace("unhandled", "first-chance");
        let retry = RETRY.replace(
            "written=672 recovered=true",
            "recovered=false reason=\"invalid stored block lengths\"",
        );
        // Ten failures in #927, each with its own retry on development builds.
        let mut lines = [&retry[..], PACKS_FAILURE, &retry, &other].repeat(5);
        lines.push(&first);
        lines.extend(["  #0  VIbe-image-b99f876b74d4a77f.dll+0x4da6315"; 40]);
        lines.extend([BREAK, "INFO title: BacktraceBreakpad"]);
        let d = diagnostics(&lines);
        assert_eq!(
            d.packs_hint(Kind::Play, BREAK_EXIT),
            Some("The game could not read a .rpf archive. Verify your game files and try again.")
        );
        assert_eq!(d.packs_hint(Kind::Shaders, BREAK_EXIT), None);
        assert_eq!(d.packs_hint(Kind::Play, Some(0xc0000005_u32 as i32)), None);
        assert_eq!(d.packs_hint(Kind::Play, None), None);
        assert_eq!(d.fault, [BREAK.trim_start_matches("VIbe: ")]);

        let hint = |lines: &[&str]| diagnostics(lines).packs_hint(Kind::Play, BREAK_EXIT);
        let other_record = RETRY.replace("4166680592", "4166668784");
        assert!(hint(&[PACKS_FAILURE, &other, &other_record, BREAK]).is_some());
        let unrelated = BREAK.replace("4da6315", "4da63150");
        for lines in [
            vec![BREAK],
            vec![PACKS_FAILURE, BREAK],
            vec![&retry, &retry, BREAK],
            vec![RETRY, RETRY, BREAK],
            vec![PACKS_FAILURE, &other, RETRY, BREAK],
            vec![PACKS_FAILURE, &other, &first],
            vec![BREAK, PACKS_FAILURE, &other],
            vec![PACKS_FAILURE, &other, &unrelated, BREAK],
            vec![PACKS_FAILURE, &other, BREAK, &unrelated],
            vec![PACKS_FAILURE, &other, BREAK, "title said: os error 1455"],
        ] {
            assert_eq!(hint(&lines), None, "{lines:?}");
        }
        for failure in [
            PACKS_FAILURE.replace("archive=\"test.rpf\" ", ""),
            PACKS_FAILURE
                .replace("test.rpf", "other.rpf")
                .replace("name=\"\"", "name=\"test.rpf\""),
            PACKS_FAILURE.replace("options=0x1", "options=0x400001"),
            PACKS_FAILURE.replace("0x8007000d", "0x80070057"),
            PACKS_FAILURE.replace("zlib (invalid stored block lengths)", "zlib before BCPack"),
            format!("INFO title: {PACKS_FAILURE}"),
        ] {
            assert_eq!(hint(&[PACKS_FAILURE, &failure, BREAK]), None, "{failure}");
        }
        for fault in [
            unrelated,
            BREAK.replace("VIbe-image-", "other-"),
            BREAK.replace("0x80000003", "0xc0000005"),
        ] {
            assert_eq!(hint(&[PACKS_FAILURE, &other, &fault]), None, "{fault}");
        }
    }

    #[test]
    fn packs_evidence_is_recent_and_scoped_to_one_childs_stderr() {
        let observe = |d: &mut Diagnostics, source, text: &str| {
            d.observe(
                &Line { source, text: text.into() },
                &text.to_ascii_lowercase(),
            );
        };
        for stdout in 0..3 {
            let mut d = Diagnostics::default();
            for (i, text) in [PACKS_FAILURE, PACKS_FAILURE, BREAK].into_iter().enumerate() {
                observe(&mut d, if i == stdout { "stdout" } else { "stderr" }, text);
            }
            assert_eq!(d.packs_hint(Kind::Play, BREAK_EXIT), None);
        }
        let mut stale = diagnostics(&[PACKS_FAILURE, PACKS_FAILURE]);
        stale.packs[0].as_mut().unwrap().0 -= Duration::from_secs(3);
        observe(&mut stale, "stderr", BREAK);
        assert_eq!(stale.packs_hint(Kind::Play, BREAK_EXIT), None);
        let mut busy = diagnostics(&[PACKS_FAILURE, PACKS_FAILURE]);
        for _ in 0..64 {
            observe(&mut busy, "stderr", "INFO title: running");
        }
        observe(&mut busy, "stderr", BREAK);
        assert_eq!(busy.packs_hint(Kind::Play, BREAK_EXIT), None);
        let mut late = diagnostics(&[PACKS_FAILURE, PACKS_FAILURE, BREAK]);
        *late.packs_breakpoint.as_mut().unwrap() -= Duration::from_secs(16);
        assert_eq!(late.packs_hint(Kind::Play, BREAK_EXIT), None);
    }

    #[test]
    fn startup_recovery_is_separate_from_the_original_process_message() {
        for (error, key) in [
            (Some(StartupError::Agility), serde_json::json!("agility")),
            (Some(StartupError::GameBuild), serde_json::json!("gameBuild")),
            (None, serde_json::Value::Null),
        ] {
            let status = serde_json::to_value(Status {
                kind: Kind::Play,
                active: false,
                failed: true,
                cancelled: false,
                message: THROW.into(),
                done: None,
                total: None,
                startup_error: error,
            })
            .unwrap();
            assert_eq!(status["message"], THROW);
            assert_eq!(status["startupError"], key);
        }
    }

    #[test]
    fn startup_recovery_requires_the_terminal_stderr_of_the_right_command() {
        for line in [HOST, SDK, &format!("{SDK} (0x887E0003)")] {
            for kind in [Kind::Play, Kind::Shaders] {
                assert_eq!(recovery(kind, 1, &[line]), Some(StartupError::Agility));
            }
        }
        assert_eq!(
            recovery(Kind::Play, 1, &[PIECES]),
            Some(StartupError::GameBuild)
        );
        assert_eq!(recovery(Kind::Shaders, 1, &[PIECES]), None);
        for text in [HOST, SDK, PIECES] {
            assert_eq!(
                recovery(Kind::Play, 1, &[text, "Error: missing file"]),
                None
            );
            assert_eq!(
                recovery(Kind::Play, 1, &["panicked at main.rs:1", text]),
                None
            );
            assert_eq!(recovery(Kind::Play, 1, &[THROW, text]), None);
            for code in [0, 78, 101, 0xC000_0005_u32 as i32, CPP] {
                assert_eq!(recovery(Kind::Play, code, &[text]), None);
            }
            let mut d = Diagnostics::default();
            d.observe(
                &Line {
                    source: "stdout",
                    text: text.into(),
                },
                &text.to_ascii_lowercase(),
            );
            assert_eq!(d.startup_error(Kind::Play, Some(1), ""), None);
        }
        for text in [
            "build          unknown (abc)",
            "Error: unrelated (0x887E0003)",
            &HOST.replace("887E0003", "887A0005"),
            &format!("INFO title: {HOST}"),
            &format!("title said: {PIECES}"),
            &format!("{PIECES} (ignored)"),
        ] {
            assert_eq!(recovery(Kind::Play, 1, &[text]), None, "{text}");
        }
    }

    #[test]
    fn sdk_recovery_correlates_the_current_host_failure_with_the_final_xdxr_throw() {
        let lines = [
            HOST,
            "INFO title: D3D12 XDXR Error:",
            THROW,
            "  #0 KERNELBASE.dll+0xc56ca",
            XDXR,
            "  title said: Unexpected internal Failure: D3D12SerializeVersionedRootSignature()",
        ];
        assert_eq!(
            recovery(Kind::Play, CPP, &lines),
            Some(StartupError::Agility)
        );
        assert_eq!(
            recovery(Kind::Play, CPP, &[HOST, THROW, XDXR, XDXR]),
            Some(StartupError::Agility)
        );
        assert_eq!(recovery(Kind::Shaders, CPP, &lines), None);
        for index in 0..3 {
            let mut d = Diagnostics::default();
            for (i, text) in [HOST, THROW, XDXR].into_iter().enumerate() {
                let source = if i == index { "stdout" } else { "stderr" };
                d.observe(
                    &Line {
                        source,
                        text: text.into(),
                    },
                    &text.to_ascii_lowercase(),
                );
            }
            assert_eq!(
                d.startup_error(Kind::Play, Some(CPP), &d.fault.join("\n")),
                None
            );
        }
        let tail = diagnostics(&lines).fault.join("\n");
        let message = diagnose_run(Kind::Play, Some(CPP), None, &tail);
        assert!(message.contains("0xE06D7363") && message.contains("D3D12 XDXR Error:"));
        for lines in [
            vec![THROW, XDXR],
            vec![HOST, THROW],
            vec![HOST, XDXR, THROW],
            vec![
                HOST,
                "INFO VIbe_gpu::host: host device: D3D12 device made",
                THROW,
                XDXR,
            ],
            vec![HOST, "panicked at shader.rs:1", THROW, XDXR],
            vec![HOST, THROW, XDXR, "VIbe: host GPU failure: device removed"],
            vec![HOST, THROW, XDXR, "title said: os error 1455"],
            vec![HOST, THROW, XDXR, "title said: bad_alloc"],
            vec![HOST, THROW, XDXR, "title said: 0x887a0005"],
            vec![HOST, THROW, XDXR, THROW, XDXR],
            vec![
                HOST,
                THROW,
                XDXR,
                "VIbe: unhandled exception 0xe06d7363 at other.dll+0x1",
                XDXR,
            ],
        ] {
            assert_eq!(recovery(Kind::Play, CPP, &lines), None, "{lines:?}");
        }
        let other = THROW.replace("887e0003", "8007000e");
        assert_eq!(recovery(Kind::Play, CPP, &[HOST, &other, XDXR]), None);
        let message = diagnose_run(Kind::Play, Some(CPP), None, &format!("{other}\n{XDXR}"));
        assert!(message.contains("out of memory") && !message.contains("Agility"));
        let unrelated = "unhandled exception 0xe06d7363 at other.dll+0x1\ntitle said: D3D12 XDXR Error: 0x887E0003";
        assert!(!diagnose_run(Kind::Play, Some(CPP), None, unrelated).contains("Agility"));
    }

    #[test]
    fn matching_crash_file_suppresses_plain_startup_recovery() {
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;
        #[cfg(windows)]
        use std::os::windows::process::ExitStatusExt;

        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join(crate::title::id());
        fs::create_dir(&data).unwrap();
        let report = RunReport {
            said: Vec::new(),
            #[cfg(unix)]
            exit: ExitStatus::from_raw(1 << 8),
            #[cfg(windows)]
            exit: ExitStatus::from_raw(1),
            pid: 42,
            started: 17,
            diagnostics: diagnostics(&[PIECES]),
        };
        let diagnose = || diagnose_exit(Kind::Play, &report, temp.path());
        let log = data.join("crashes.log");
        fs::write(
            &log,
            "unix time 16, process 42\nwindows commit limit reached",
        )
        .unwrap();
        assert_eq!(diagnose().1, Some(StartupError::GameBuild));
        fs::write(
            &log,
            "unix time 17, process 42\nwindows commit limit reached",
        )
        .unwrap();
        let (message, hint) = diagnose();
        assert!(message.contains("os error 1455"));
        assert_eq!(hint, None);
    }

    #[test]
    fn breakpoint_hints_require_the_actual_game_fault_site() {
        let diagnose = |tail: &str| diagnose_run(Kind::Play, Some(0x8000_0003_u32 as i32), None, tail);
        let direct = "unhandled exception 0x80000003 at VIbe-image-test.dll+0x2219650";
        // #485: +0x2219650 was frame 1. The breakpoint was at +0x22106e0.
        let frame = "VIbe: unhandled exception 0x80000003 at VIbe-image-test.dll+0x22106e0\n\
                     #1  VIbe-image-test.dll+0x2219650\n#2  VIbe-image-test.dll+0x2237178";
        for tail in [
            frame.to_owned(),
            format!("{direct}\n{frame}"),
            format!("{direct}0"),
            direct.replace("VIbe-image-test", "other"),
            direct.replace("0x80000003", "0xc0000005"),
            direct.replace("unhandled exception", "first-chance exception"),
        ] {
            let message = diagnose(&tail);
            assert!(!message.contains("DLAA") && !message.contains("Missing or corrupted"), "{message}");
        }
        for header in [direct.to_owned(), format!("VIbe: {direct}")] {
            assert!(diagnose(&header).contains("If you use Native/DLAA"));
        }
    }

    #[test]
    fn crash_record_is_scoped_to_this_process_and_launch() {
        let log = format!(
            "unix time 17, process 42\nVIbe: panic on thread \"worker\": os error 1455\n\
             unix time 19, process 42\nVIbe: unhandled exception 0xc000001d at VIbe.exe+0x28589f\n{}\
             unix time 20, process 142\nVIbe: host GPU failure: device removed\n",
            "  #1  other.dll+0x1\n".repeat(40)
        );
        let record = latest_crash_record(&log, 42, 18).unwrap();
        assert!(record.starts_with("VIbe: unhandled exception"));
        assert!(!record.contains("1455") && !record.contains("device removed"));
        assert_eq!(latest_crash_record(&log, 42, 20), None);
        assert_eq!(latest_crash_record(&log, 2, 18), None);
    }

    #[test]
    fn illegal_instruction_only_reports_a_matching_site() {
        let code = Some(0xC000_001D_u32 as i32);
        let tail = "VIbe: unhandled exception 0xc000001d at VIbe.exe+0x28589f (code 07 85 e9)";
        let message = diagnose_run(Kind::Play, code, None, tail);
        assert!(message.contains("illegal instruction (0xC000001D) at vibe.exe+0x28589f"));
        assert!(!message.contains("07 85"));
        for invalid in [
            String::new(),
            tail.replace("28589f", "xyz"),
            format!("{tail}\nVIbe: unhandled exception 0xc0000005 at other.dll+0x1"),
        ] {
            let text = diagnose_run(Kind::Shaders, code, None, &invalid);
            assert!(text.starts_with("Setup stopped on an illegal instruction (0xC000001D)."));
        }
    }

    #[test]
    fn gpu_exits_keep_their_code_even_after_a_caught_panic() {
        for code in [0x887A_0005_u32, 0x887A_0006, 0x887A_0007] {
            for kind in [Kind::Play, Kind::Shaders] {
                let text = diagnose_run(kind, Some(code as i32), Some("panicked at mips.rs:42"), "");
                assert!(text.starts_with(&format!("GPU failure (0x{code:08X})")), "{text}");
            }
        }
    }

    #[test]
    fn fast_fail_needs_evidence_before_identifying_a_cause() {
        let panic = Some("panicked at mips.rs:42");
        let code = Some(0xC000_0409_u32 as i32);
        for exit in [code, Some(101)] {
            let text = diagnose_run(Kind::Play, exit, panic, "");
            assert!(text.contains("internal VIbe error") && text.contains("mips.rs:42"));
            let pagefile = diagnose_run(Kind::Play, exit, panic, "The paging file is too small (os error 1455)");
            assert!(pagefile.contains("os error 1455"));
            let memory = diagnose_run(Kind::Play, exit, panic, "LLVM ERROR: out of memory");
            assert!(memory.contains("LLVM") && !memory.contains("1455"));
            let gpu = diagnose_run(Kind::Play, exit, panic, "VIbe: host GPU failure: device removed");
            assert!(gpu.contains("GPU failure") && !gpu.contains("internal VIbe error"));
        }
        let fault = "unhandled exception 0xc0000409 at other.dll+0x1234";
        for text in [
            diagnose_run(Kind::Play, code, None, ""),
            diagnose_run(Kind::Play, code, panic, fault),
            diagnose_run(Kind::Play, Some(0xC000_0005_u32 as i32), panic, ""),
        ] {
            assert!(!text.contains("internal VIbe error") && !text.contains("VRAM"), "{text}");
        }
    }

    #[test]
    fn cpp_exceptions_show_what_was_thrown() {
        let tail = "unhandled exception 0xe06d7363 at KERNELBASE.dll+0xc569a (C++ .J = 0x887e0003 thrown)\ntitle said: D3D12 XDXR Error:";
        let message = diagnose_run(Kind::Play, Some(0xE06D_7363_u32 as i32), None, tail);
        assert!(message.contains("0xE06D7363"), "{message}");
        assert!(message.contains("D3D12 XDXR Error:"), "{message}");
        let message = diagnose_run(Kind::Play, Some(0xE06D_7363_u32 as i32), None, "");
        assert!(message.contains("Update your GPU driver"), "{message}");
        assert!(!message.contains("exit code"), "{message}");
    }

    #[test]
    fn a_crash_of_the_setup_gets_its_own_advice() {
        let message = diagnose_run(Kind::Shaders, Some(0xC000_0005_u32 as i32), None, "");
        assert!(message.starts_with("The setup crashed (0xC0000005)."), "{message}");
        assert!(!message.contains("Frame Generation"), "{message}");
    }

    #[test]
    fn panics_are_not_reported_as_vram_problems() {
        let text = diagnose_panic(
            Kind::Shaders,
            Some(101),
            "panicked at crates\\VIbe-shader\\src\\emit\\bitcode\\opt.rs:4211:27:",
        );
        assert!(text.contains("internal VIbe error (0x00000065)"));
        assert!(text.contains("opt.rs:4211"));
        assert!(!text.contains("VRAM"));
    }

    #[test]
    fn truekeys_requires_both_loaders_and_the_ini() {
        let temp = tempfile::tempdir().unwrap();
        let game = temp.path();
        let ini = game.join("truekeys.ini");
        let original = game.join("amd_fidelityfx_loader_xbox_original.dll");
        let loader = game.join("amd_fidelityfx_loader_xbox.dll");
        let check = |dir: &Path, expected: bool| {
            let mut child = command("VIbe.exe");
            assert_eq!(apply_truekeys_compat(&mut child, dir), expected);
            let change = child.get_envs().find(|(key, _)| *key == RAW_MOUSE_THREAD);
            if expected {
                assert_eq!(change.unwrap().1, Some("0".as_ref()));
            } else {
                assert!(change.is_none());
            }
        };
        check(Path::new(""), false);
        check(game, false);
        fs::write(&ini, b"").unwrap();
        check(game, false);
        fs::write(&loader, b"restored").unwrap();
        check(game, false); // Uninstalled, with a leftover INI.
        fs::rename(&loader, &original).unwrap();
        check(game, false); // Interrupted before installing the replacement.
        fs::copy(&original, &loader).unwrap();
        check(game, false); // Manual restore kept both the backup and INI.
        fs::write(&loader, []).unwrap();
        check(game, false);
        fs::write(&loader, b"replaced").unwrap();
        check(game, true); // Equal length, different contents.
        fs::write(&loader, b"replacement").unwrap();
        check(game, true);
        fs::remove_file(&ini).unwrap();
        check(game, false);
    }

    /// An app folder with everything made, and what starts the title there.
    fn ready(temp: &Path) -> (Config, PathBuf) {
        let (config, root, _) = local_base::tests::installed(temp, true);
        (config, root)
    }

    #[test]
    fn play_falls_back_only_for_missing_saved_bindings() {
        let temp = tempfile::tempdir().unwrap();
        let (mut config, root) = ready(temp.path());
        let game = config.paths.game_dir.clone();
        config.paths.bindings = root.join("moved").join("bindings.ini");
        let selected = |cfg: &Config| {
            let child = prepare_command(cfg, &root).unwrap();
            child
                .get_envs()
                .find(|(k, _)| *k == "VIbe_MNK_BINDINGS")
                .and_then(|(_, v)| v.map(PathBuf::from))
                .unwrap()
        };
        let default = game.join("bindings.ini");
        assert_eq!(selected(&config), default);
        assert!(default.is_file() && !config.paths.bindings.exists());
        fs::write(&default, b"existing custom bindings").unwrap();
        assert_eq!(selected(&config), default);
        assert_eq!(fs::read(&default).unwrap(), b"existing custom bindings");
        config.paths.bindings = root.join("custom.ini");
        fs::write(&config.paths.bindings, b"custom").unwrap();
        assert_eq!(selected(&config), config.paths.bindings);
        config.paths.bindings = game.join("title.exe");
        let err = prepare_command(&config, &root).unwrap_err();
        assert!(format!("{err:#}").contains("Key bindings file"));
    }

    #[test]
    fn play_sets_dlss_int8_environment_only_when_enabled() {
        let temp = tempfile::tempdir().unwrap();
        let (mut config, root) = ready(temp.path());
        let runtime = config.paths.game_dir.join("bin").join("dlss-int8");
        fs::create_dir_all(&runtime).unwrap();
        fs::write(runtime.join("dlssg_sm86.dll"), b"marker").unwrap();

        let child = prepare_command(&config, &root).unwrap();
        assert!(child.get_envs().all(|(key, value)| {
            !key.to_string_lossy().starts_with("VIbe_DLSS_INT8") || value.is_none()
        }));

        config.launch.dlss_int8 = "m-int8".into();
        let child = prepare_command(&config, &root).unwrap();
        let env: std::collections::HashMap<_, _> = child.get_envs().collect();
        assert_eq!(
            env[std::ffi::OsStr::new("VIbe_DLSS_INT8")],
            Some(std::ffi::OsStr::new("m-int8"))
        );
        assert_eq!(
            env[std::ffi::OsStr::new("VIbe_DLSS_INT8_DIR")],
            Some(runtime.as_os_str())
        );
    }

    #[test]
    fn the_title_starts_with_what_it_knows() {
        let temp = tempfile::tempdir().unwrap();
        let (config, root, _) = local_base::tests::installed(temp.path(), false);
        let error = prepare_command(&config, &root).unwrap_err().to_string();
        assert!(error.contains("not set up yet"), "{error}");

        let (mut config, root, dir) = local_base::tests::installed(temp.path(), true);
        // A program and shaders of VIbe 1.0 in the same folder change nothing.
        for file in ["dlss/nvngx_dlss.dll", "dlss/nvngx_dlssd.dll", "streamline/sl.interposer.dll", "mfg/MFGUnlocker.dll", "shader-replace/x", "VIbe.exe"] {
            fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            fs::write(root.join(file), b"x").unwrap();
        }
        let look = |config: &Config| {
            let child = prepare_command(config, &root).unwrap();
            assert_eq!(child.get_program(), dir.join("VIbe.exe"));
            assert_eq!(child.get_current_dir(), Some(dir.as_path()));
            let env: std::collections::HashMap<String, PathBuf> =
                child.get_envs().filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.into()))).collect();
            (child.get_args().map(|a| a.to_str().unwrap().to_owned()).collect::<Vec<_>>(), env)
        };
        config.launch.console = "series-x".into();
        let (args, env) = look(&config);
        // No `run`, no options of VIbe's own, no other folder than its own.
        assert_eq!(args, ["-skipToIIS"]);
        assert_eq!(env["VIbe_DATA_DIR"], config.paths.data_dir.join("bases").join(bases::BASE_ID));
        assert_eq!(env["VIbe_CACHE_DIR"], config.paths.cache_dir.join("bases").join(bases::BASE_ID));
        assert_eq!(env["VIbe_PC_STREAMLINE_PATH"], root.join("streamline"));
        assert_eq!((env["VIbe_PC_DLSS"].to_str(), env["VIbe_RR"].to_str()), (Some("1"), Some("off")));
        for key in [
            "VIbe_MFG_UNLOCKER", "VIbe_SHADER_REPLACE", "VIbe_MODS_DIR", "VIbe_CONSOLE", "VIbe_RESOLUTION",
            "VIbe_PC_FSR_PATH", "VIbe_PC_XESS_PATH", "VIbe_ASYNC_COMPUTE", "VIbe_D3D12_DRED",
        ] {
            assert!(!env.contains_key(key), "{key}");
        }
        assert_eq!(fs::read(root.join("VIbe.exe")).unwrap(), b"x");

        settings::save(&config.paths.data_dir, &Values::from([("ray_reconstruction".into(), "on".into())])).unwrap();
        config.launch.console = "series-s".into();
        config.launch.skip_intro = false;
        let (args, env) = look(&config);
        assert!(args.is_empty());
        assert_eq!((env["VIbe_RR"].to_str(), env["VIbe_CONSOLE"].to_str()), (Some("on"), Some("series-s")));
        assert_eq!(env["VIbe_RESOLUTION"].to_str(), Some("1920x1080"));
        config.launch.resolution = "2560x1440".into();
        assert_eq!(look(&config).1["VIbe_RESOLUTION"].to_str(), Some("2560x1440"));

        // FSR and XeSS once what loads them is there, and a chosen mods folder.
        for file in ["fsr/amd_fidelityfx_loader_dx12.dll", "xess/libxess.dll"] {
            fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            fs::write(root.join(file), b"x").unwrap();
        }
        config.paths.mods_dir = temp.path().join("my mods");
        fs::create_dir(&config.paths.mods_dir).unwrap();
        let env = look(&config).1;
        assert_eq!((&env["VIbe_PC_FSR_PATH"], &env["VIbe_PC_XESS_PATH"]), (&root.join("fsr"), &root.join("xess")));
        assert_eq!(env["VIbe_MODS_DIR"], config.paths.mods_dir);
        config.launch.disable_native_mods = true;
        let env = look(&config).1;
        assert!(env["VIbe_NO_MODS"].to_str() == Some("1") && !env.contains_key("VIbe_MODS_DIR"));
    }

    #[test]
    fn a_setups_count_is_read_as_it_goes() {
        let (send, receive) = mpsc::channel();
        let said = "Looking...\r\n\r  16 of 400 programs (4%), about a minute left   \r  400 of 400 programs (100%), about a minute left  \r\nDone\n";
        read_lines(said.as_bytes(), "stdout", true, send);
        let lines: Vec<String> = receive.iter().map(|line| line.text).collect();
        assert_eq!(lines.iter().filter_map(|l| progress(l)).collect::<Vec<_>>(), [(16, 400), (400, 400)]);
        assert_eq!((lines.len(), lines[0].as_str(), lines[3].as_str()), (4, "Looking...", "Done"));
        assert_eq!(progress("12 of 40 parts are there from before."), None);
        assert_eq!(cannot_start("ERROR x::start: the game cannot start: it is running already"), Some("it is running already"));
    }

    #[test]
    fn a_launch_sets_each_option_that_is_not_as_usual() {
        let temp = tempfile::tempdir().unwrap();
        let (mut config, root) = ready(temp.path());
        config.profile.name = "Player".into();
        let set = |config: &Config| -> std::collections::BTreeSet<String> {
            let child = prepare_command(config, &root).unwrap();
            child.get_envs().filter(|(_, v)| v.is_some()).map(|(k, _)| k.to_str().unwrap().to_owned()).collect()
        };
        let usual = set(&config);
        for key in ["VIbe_LOG", "VIbe_GAME_DIR", "VIbe_GAMERTAG", "VIbe_RT", "VIbe_PERF_OVERLAY", "VIbe_ULTRAWIDE", "VIbe_OVERLAY_THEME", "VIbe_DLSS_PATH"] {
            assert!(usual.contains(key), "{key}");
        }
        let launch = &mut config.launch;
        launch.resolution = "1920x1080".into();
        launch.dlss_preset = "K".into();
        launch.dlss_int8 = "m-int8".into();
        launch.owned_addons = "ADDON0001, ADDON0002".into();
        launch.allow_tearing = false;
        launch.weather_fix = true;
        launch.game_language = "de-DE".into();
        launch.ds_input = PlayStationInput::Native;
        launch.ds_triggers = false;
        launch.ds_haptics = false;
        launch.ds_lightbar = "off".into();
        launch.disable_native_mods = true;
        launch.gpu_crash_diagnostics = true;
        let more = [
            "VIbe_DLSS_PRESET", "VIbe_DLSS_INT8", "VIbe_DLSS_INT8_DIR", "VIbe_OWNED", "VIbe_NO_TEARING", "VIbe_WEATHER_FIX",
            "VIbe_GAME_LANGUAGE", "VIbe_DUALSENSE", "VIbe_DS_TRIGGERS", "VIbe_DS_HAPTICS", "VIbe_DS_LIGHTBAR", "VIbe_NO_MODS",
            "VIbe_D3D12_DRED",
        ];
        let all = set(&config);
        for key in more {
            assert!(all.contains(key) && !usual.contains(key), "{key}");
        }
    }

    #[test]
    fn playstation_input_is_set_only_when_chosen_and_apart_from_the_effects() {
        let temp = tempfile::tempdir().unwrap();
        let (mut config, root) = ready(temp.path());
        assert!(!config.launch.gpu_crash_diagnostics, "off by default");
        let launch_env = |child: &Command, name: &str| {
            child
                .get_envs()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .and_then(|(_, value)| value.map(|v| v.to_owned()))
        };
        let child = prepare_command(&config, &root).unwrap();
        assert_eq!(launch_env(&child, "VIbe_D3D12_DRED"), None);
        assert_eq!(config.launch.ds_input, PlayStationInput::Auto);
        assert_eq!(launch_env(&child, "VIbe_DUALSENSE"), None);
        config.launch.gpu_crash_diagnostics = true;
        for (mode, hid) in [(PlayStationInput::Native, Some("native".into())), (PlayStationInput::Auto, None)] {
            config.launch.ds_input = mode;
            for enabled in [true, false] {
                config.launch.ds_triggers = enabled;
                config.launch.ds_haptics = enabled;
                config.launch.ds_trigger_strength = "weak".into();
                config.launch.ds_lightbar = "amber".into();
                let child = prepare_command(&config, &root).unwrap();
                assert_eq!(launch_env(&child, "VIbe_D3D12_DRED"), Some("1".into()));
                assert_eq!(launch_env(&child, "VIbe_DUALSENSE"), hid);
                assert_eq!(launch_env(&child, "VIbe_DS_SDL"), None);
                assert_eq!(launch_env(&child, "VIbe_DS_TRIGGER_STRENGTH"), Some("weak".into()));
                assert_eq!(launch_env(&child, "VIbe_DS_LIGHTBAR"), Some("amber".into()));
                for key in ["VIbe_DS_TRIGGERS", "VIbe_DS_HAPTICS"] {
                    assert_eq!(launch_env(&child, key), (!enabled).then(|| "0".into()));
                }
            }
        }
    }
}
