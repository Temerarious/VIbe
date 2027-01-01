use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    local_base,
    settings::{self, DEFAULT},
};

/// Programs of ours that a game folder may also hold, never the title's.
const OUR_PROGRAMS: &[&str] = &["vibe.exe", "vibe-translation.exe", "vibe-launcher.exe", "vibe-launcher-next.exe", "vibe-maker.exe", "shadermaker.exe"];

/// The title's executable in `dir`: the largest program there that is not
/// one of ours. The title is never named: its program is the folder's
/// largest by far. A folder holding one also gives the title's id
/// (`crate::title::learn`).
pub fn title_exe(dir: &Path) -> Option<PathBuf> {
    let exe = largest_exe(dir)?;
    crate::title::learn(dir);
    Some(exe)
}

fn largest_exe(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
        .filter(|p| p.file_name().is_none_or(|n| !OUR_PROGRAMS.contains(&n.to_string_lossy().to_ascii_lowercase().as_str())))
        .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0))
}
pub const THEME_TOKENS: &[&str] = &[
    "bg",
    "bg-elevated",
    "surface",
    "surface-hover",
    "border",
    "border-strong",
    "fg",
    "fg-muted",
    "fg-subtle",
    "accent",
    "accent-fg",
    "ok",
    "warn",
    "danger",
];

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Paths {
    pub game_dir: PathBuf,
    /// The folder VIbe is installed in: the runtimes and `bases/` are there.
    /// Found anew each time the launcher starts (`find_app_dir`).
    pub app_dir: PathBuf,
    /// VIbe 1.0's program, where an earlier launcher used one. Only its folder
    /// is of use here; it stays in the file for that launcher.
    #[serde(rename = "VIbeExe", skip_serializing_if = "no_path")]
    pub VIbe_exe: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub bindings: PathBuf,
    /// Extra mods folder (`VIbe_MODS_DIR`), searched before `mods` beside VIbe.exe.
    pub mods_dir: PathBuf,
    /// What an earlier launcher keeps here and this one does not use.
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

fn no_path(path: &Path) -> bool {
    path.as_os_str().is_empty()
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayStationInput {
    #[default]
    Auto,
    Native,
}

// Read the old checkbox only when the new selection is absent. A serde
// alias would reject configs containing both keys as a duplicate field.
mod ds_input {
    use super::PlayStationInput;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PlayStationInput, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct SavedInput {
            ds_input: Option<String>,
            #[serde(default)]
            ds_prefer_native: bool,
        }
        let saved = SavedInput::deserialize(deserializer)?;
        // (VIbe 1.0 also had "sdl", which is not here.)
        let native = saved.ds_input.map_or(saved.ds_prefer_native, |input| input == "native");
        Ok(if native { PlayStationInput::Native } else { PlayStationInput::Auto })
    }

    pub fn serialize<S: Serializer>(mode: &PlayStationInput, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map([("dsInput", mode)])
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LaunchOptions {
    pub console: String,
    pub resolution: String,
    pub skip_intro: bool,
    /// Store ids of the add-ons the user owns, separated by commas
    /// (`VIbe_OWNED`). Empty: none.
    pub owned_addons: String,
    pub dlss_preset: String,
    pub dlss_int8: String,
    pub rt: String,
    pub subrender_workers: u8,
    pub perf_overlay: bool,
    pub auto_minimize: bool,
    pub game_language: String,
    pub ultrawide: bool,
    pub disable_native_mods: bool,
    pub allow_tearing: bool,
    pub weather_fix: bool,
    pub gpu_crash_diagnostics: bool,
    #[serde(flatten, with = "ds_input")]
    pub ds_input: PlayStationInput,
    pub ds_triggers: bool,
    pub ds_trigger_strength: String,
    pub ds_lightbar: String,
    pub ds_haptics: bool,
    pub dstorage_cache_gb: Option<u64>,
    /// Whose options these are: `bases::BASE_ID`, or in a file from an earlier
    /// launcher also VIbe 1.0's (`from_earlier`).
    pub translation_base: String,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            console: "series-s".into(),
            resolution: DEFAULT.into(),
            skip_intro: true,
            owned_addons: String::new(),
            dlss_preset: DEFAULT.into(),
            dlss_int8: "off".into(),
            rt: "hardware".into(),
            subrender_workers: 8,
            perf_overlay: false,
            auto_minimize: true,
            game_language: "auto".into(),
            ultrawide: false,
            disable_native_mods: false,
            allow_tearing: true,
            weather_fix: false,
            gpu_crash_diagnostics: false,
            ds_input: PlayStationInput::Auto,
            ds_triggers: true,
            ds_trigger_strength: "strong".into(),
            ds_lightbar: "dynamic".into(),
            ds_haptics: true,
            dstorage_cache_gb: None,
            translation_base: crate::bases::BASE_ID.into(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Theme {
    pub preset: String,
    pub colors: settings::Values,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            preset: "ember".into(),
            colors: Default::default(),
        }
    }
}

/// Use the Windows display language, which may differ from the regional format.
pub fn system_language() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
        let mut name = [0u16; 85];
        // SAFETY: the default sort ID is zero. The binding supplies the buffer length.
        let n = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
        if n > 1 {
            return String::from_utf16(&name[..n as usize - 1]).ok();
        }
    }
    None
}

fn default_language() -> String {
    "auto".into()
}

pub const SUPPORTED_LANGUAGES: &[&str] = &[
    "auto", "ar", "en", "zh-CN", "zh-TW", "es", "pt-BR", "fr", "de", "ru", "it", "pl", "tr", "ko",
];

pub const SUPPORTED_GAME_LANGUAGES: &[&str] = &[
    "auto", "en-US", "fr-FR", "de-DE", "it-IT", "es-ES", "es-MX", "pt-BR", "pt-PT", "ru-RU",
    "pl-PL", "ko-KR", "zh-CN", "zh-TW",
];

/// The profile the title starts under: its id and the name the title shows
/// (`VIbe_GAMERTAG`). Empty for a launcher without profiles: the offline
/// player.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct ActiveProfile {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Config {
    pub paths: Paths,
    pub launch: LaunchOptions,
    pub theme: Theme,
    #[serde(default = "default_language")]
    pub language: String,
    /// The profile the title starts under (`crate::profiles`); its data
    /// folder is `paths.data_dir`.
    pub profile: ActiveProfile,
    /// The launch options of VIbe 1.0, as an earlier launcher left them
    /// (`from_earlier`). Nothing here reads them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub base_launch: BTreeMap<String, Value>,
    /// The launch options of the methods that are not in use, where they have their own: Native 2.0's by its id, and
    /// those Native and Translation share by Native's. The page exchanges them when the method is changed.
    #[serde(rename = "methodLaunch", skip_serializing_if = "BTreeMap::is_empty")]
    pub method_launch: BTreeMap<String, LaunchOptions>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            paths: Paths::default(),
            launch: LaunchOptions::default(),
            theme: Theme::default(),
            language: default_language(),
            profile: ActiveProfile::default(),
            base_launch: Default::default(),
            method_launch: Default::default(),
        }
    }
}

impl Config {
    pub fn initial(base: &Path) -> Self {
        let from_env = |key| {
            env::var_os(key)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let cwd = env::current_dir().ok();
        let launcher = env::current_exe().ok();
        let beside = launcher.as_deref().and_then(Path::parent);
        let game_dir = from_env("VIbe_GAME_DIR")
            .or_else(|| {
                [cwd.as_deref(), beside, beside.and_then(Path::parent)]
                    .into_iter()
                    .flatten()
                    .find(|dir| title_exe(dir).is_some())
                    .map(Path::to_owned)
            })
            .unwrap_or_default();
        let bindings = from_env("VIbe_MNK_BINDINGS").unwrap_or_else(|| {
            let file = game_dir.join("bindings.ini");
            if file.is_absolute() && file.is_file() {
                file
            } else {
                PathBuf::new()
            }
        });
        let data_dir = from_env("VIbe_DATA_DIR")
            .or_else(|| existing_subdir(&game_dir, "data"))
            .or_else(|| beside.and_then(|dir| existing_subdir(dir, "data")))
            .unwrap_or_else(|| base.join("data"));
        // A portable install keeps its cache beside the launcher (#709).
        let cache_dir = from_env("VIbe_CACHE_DIR")
            .or_else(|| beside.and_then(|dir| existing_subdir(dir, "cache")))
            .unwrap_or_else(|| base.join("cache"));
        let mut paths = Paths { game_dir, data_dir, bindings, cache_dir, ..Paths::default() };
        paths.app_dir = find_app_dir(&paths, beside);
        Self { paths, ..Self::default() }
    }

    pub fn load(base: &Path) -> Result<Self> {
        let path = base.join("launcher-config.json");
        match fs::read(&path) {
            Ok(bytes) => {
                // serde_json rejects a UTF-8 byte order mark, which Windows editors add.
                let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
                let reading = || format!("Reading {}", path.display());
                let mut saved: Value = serde_json::from_slice(json).with_context(reading)?;
                let mut dirty = from_earlier(&mut saved);
                let mut config: Self = serde_json::from_value(saved).with_context(reading)?;
                crate::bases::choose(&config);
                let launcher = env::current_exe().ok();
                let app_dir = find_app_dir(&config.paths, launcher.as_deref().and_then(Path::parent));
                if app_dir != config.paths.app_dir {
                    config.paths.app_dir = app_dir;
                    dirty = true;
                }
                if !supported_resolution(&config.launch.resolution) {
                    config.launch.resolution = DEFAULT.into();
                    dirty = true;
                }
                let clamped = config.launch.subrender_workers.clamp(5, 8);
                if clamped != config.launch.subrender_workers {
                    config.launch.subrender_workers = clamped;
                    dirty = true;
                }
                if config.launch.rt != "hardware" {
                    config.launch.rt = "hardware".into();
                    dirty = true;
                }
                if !SUPPORTED_LANGUAGES.contains(&config.language.as_str()) {
                    config.language = default_language();
                    dirty = true;
                }
                if !SUPPORTED_GAME_LANGUAGES.contains(&config.launch.game_language.as_str()) {
                    config.launch.game_language = "auto".into();
                    dirty = true;
                }
                if dirty {
                    let _ = config.save(base);
                }
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::initial(base)),
            Err(error) => Err(error).with_context(|| format!("Opening {}", path.display())),
        }
    }

    pub fn save(&self, base: &Path) -> Result<()> {
        // (The sizes offered are those of its method.)
        crate::bases::choose(self);
        self.validate()?;
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        let path = base.join("launcher-config.json");
        back_up_unreadable(&path)?;
        settings::atomic_write(&path, &bytes)
    }

    pub fn validate(&self) -> Result<()> {
        let options = &self.launch;
        ensure!(
            matches!(options.console.as_str(), "series-x" | "series-s"),
            "Choose a console"
        );
        ensure!(supported_resolution(&options.resolution), "Choose a supported resolution");
        ensure!(
            matches!(
                options.dlss_preset.as_str(),
                "default" | "M" | "L" | "K" | "J" | "E" | "D" | "C" | "B" | "A"
            ),
            "Choose a supported DLSS preset"
        );
        ensure!(
            matches!(
                options.dlss_int8.as_str(),
                "off"
                    | "auto-precision"
                    | "auto-performance"
                    | "m-int8"
                    | "m-perf"
                    | "l-int8"
                    | "l-perf"
            ),
            "Choose a supported DLSS INT8 mode"
        );
        ensure!(
            matches!(options.rt.as_str(), "hardware" | "off"),
            "Choose a ray tracing mode"
        );
        ensure!(
            SUPPORTED_LANGUAGES.contains(&self.language.as_str()),
            "Choose a supported launcher language"
        );
        ensure!(
            SUPPORTED_GAME_LANGUAGES.contains(&options.game_language.as_str()),
            "Choose a supported game language"
        );
        ensure!(
            (5..=8).contains(&options.subrender_workers),
            "Subrender workers must be between 5 and 8"
        );
        ensure!(
            options
                .dstorage_cache_gb
                .is_none_or(|amount| amount <= (u64::MAX >> 30)),
            "DirectStorage cache cap is too large"
        );
        ensure!(
            matches!(
                self.theme.preset.as_str(),
                "ember" | "obsidian" | "paper" | "zinc" | "chalk"
            ),
            "Unknown theme"
        );
        for (key, value) in &self.theme.colors {
            let digits = value.strip_prefix('#').unwrap_or("");
            ensure!(
                THEME_TOKENS.contains(&key.as_str())
                    && digits.len() == 6
                    && digits.bytes().all(|digit| digit.is_ascii_hexdigit()),
                "Invalid theme color {key}"
            );
        }
        Ok(())
    }
}

fn supported_resolution(size: &str) -> bool {
    size == DEFAULT
        || settings::of()
            .iter()
            .any(|def| def.key == "resolution" && def.choices.iter().any(|(text, _)| text == size))
}

/// Makes a file whose active base is VIbe 1.0, or one that is not known here,
/// this version's. Its launch options are kept for the earlier launcher. Those
/// saved for VIbe 2.0 before come back; without any it begins with 1.0's, less
/// what it does not have. Everything else in the file stays.
fn from_earlier(saved: &mut Value) -> bool {
    let id = crate::bases::BASE_ID;
    let Some(all) = saved.as_object_mut() else { return false };
    let Some(launch) = all.get("launch").filter(|launch| launch.is_object()).cloned() else { return false };
    let base = launch["translationBase"].as_str().map(str::trim).filter(|base| !base.is_empty());
    let base = base.unwrap_or(crate::bases::EARLIER_ID).to_owned();
    if [id, crate::bases::TRANSLATION_ID, crate::bases::NATIVE_2_ID].contains(&base.as_str()) {
        return false;
    }
    let kept = all.entry("base_launch").or_insert_with(|| Value::Object(Default::default()));
    if !kept.is_object() {
        *kept = Value::Object(Default::default());
    }
    let kept = kept.as_object_mut().expect("made an object above");
    let mut next = kept.remove(id).filter(Value::is_object).unwrap_or_else(|| launch.clone());
    next["translationBase"] = id.into();
    kept.insert(base, launch);
    all.insert("launch".into(), next);
    true
}

/// The folder VIbe is installed in: the launcher's own, unless its programs
/// are only where they were before or beside VIbe 1.0's.
fn find_app_dir(paths: &Paths, launcher: Option<&Path>) -> PathBuf {
    let before = Some(paths.app_dir.as_path());
    let earlier = paths.VIbe_exe.parent();
    fn whole<'a>(dirs: [Option<&'a Path>; 3]) -> impl Iterator<Item = PathBuf> + 'a {
        dirs.into_iter().flatten().filter(|dir| dir.is_absolute()).map(Path::to_owned)
    }
    whole([launcher, before, earlier])
        .find(|dir| local_base::available(&crate::bases::program_dir(dir)))
        .or_else(|| whole([before, earlier, launcher]).find(|dir| dir.is_dir()))
        .unwrap_or_default()
}

/// Bootstrap falls back to defaults when the saved config cannot be read. Keep
/// the original bytes beside it before the first save overwrites them, so the
/// file can still be repaired (VTLE PR #5043). Readable files with values this
/// build rejects are repaired on load instead.
fn back_up_unreadable(path: &Path) -> Result<()> {
    use std::io::Write;

    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("Opening {}", path.display())),
    };
    let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    if serde_json::from_slice::<Config>(json).is_ok() {
        return Ok(());
    }
    let mut index = 0u32;
    loop {
        let name = match index {
            0 => "launcher-config.json.bak".to_owned(),
            n => format!("launcher-config.json.bak.{n}"),
        };
        let backup = path.with_file_name(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&backup) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
                    drop(file);
                    // A partial copy is no backup: remove our own file.
                    let _ = fs::remove_file(&backup);
                    return Err(error).with_context(|| format!("Backing up {}", path.display()));
                }
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => index += 1,
            Err(error) => return Err(error).with_context(|| format!("Creating {}", backup.display())),
        }
    }
}

pub fn absolute(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute(), "Choose an absolute path");
    // Keep the user-facing Windows path syntax for arguments and environment variables.
    Ok(path.to_owned())
}

fn is_in_source_tree(path: &Path) -> bool {
    path.ancestors().any(|dir| dir.join(".VIbe-root").is_file())
}

pub fn writable_dir(path: &Path) -> Result<PathBuf> {
    let path = absolute(path)?;
    let parent = path
        .ancestors()
        .find(|dir| dir.exists())
        .context("This drive does not exist")?;
    let resolved = parent.canonicalize()?;
    ensure!(resolved.is_dir(), "{} is a file", parent.display());
    ensure!(
        !is_in_source_tree(&resolved),
        "Choose a folder outside the VIbe source tree"
    );
    Ok(path)
}

/// `<dir>/<name>` when `dir` is absolute and already holds that folder:
/// the `data` and `cache` folders of a packaged or portable install.
fn existing_subdir(dir: &Path, name: &str) -> Option<PathBuf> {
    let sub = dir.join(name);
    (sub.is_absolute() && sub.is_dir()).then_some(sub)
}

pub fn data_dir(path: &Path) -> Result<PathBuf> {
    let dir = writable_dir(path)?;
    writable_dir(&dir.join(crate::title::id()))?;
    Ok(dir)
}

pub fn validate_path(key: &str, path: &Path) -> Result<()> {
    match key {
        "gameDir" => {
            ensure!(
                title_exe(&absolute(path)?).is_some(),
                "Select the folder containing the title's executable"
            );
        }
        "dataDir" => {
            data_dir(path)?;
        }
        "cacheDir" => {
            writable_dir(path)?;
        }
        "modsDir" => {
            ensure!(
                path.as_os_str().is_empty() || absolute(path)?.is_dir(),
                "Select a mods folder"
            );
        }
        "bindings" => {
            let ext = "ini";
            ensure!(
                path.as_os_str().is_empty()
                    || (absolute(path)?.is_file()
                        && path
                            .extension()
                            .is_some_and(|given| given.eq_ignore_ascii_case(ext))),
                "Select an existing .{ext} file"
            );
        }
        _ => anyhow::bail!("Unknown path field"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playstation_input_migrates_the_checkbox_and_round_trips_one_choice() {
        use PlayStationInput::{Auto, Native};
        for (json, expected) in [
            (r#"{}"#, Auto),
            (r#"{"launch":{}}"#, Auto),
            (r#"{"launch":{"dsPreferNative":false}}"#, Auto),
            (r#"{"launch":{"dsPreferNative":true}}"#, Native),
            (r#"{"launch":{"dsPreferNative":true,"dsInput":"sdl"}}"#, Auto),
            (r#"{"launch":{"dsInput":"auto","dsPreferNative":true}}"#, Auto),
        ] {
            let config: Config = serde_json::from_str(json).unwrap();
            assert_eq!(config.launch.ds_input, expected);
        }
        let mut config = Config::default();
        config.launch.ds_triggers = false;
        config.launch.ds_haptics = false;
        config.launch.ds_trigger_strength = "weak".into();
        config.launch.ds_lightbar = "amber".into();
        for (mode, value) in [(Native, "native"), (Auto, "auto")] {
            config.launch.ds_input = mode;
            config.validate().unwrap();
            let saved = serde_json::to_value(&config).unwrap();
            assert_eq!(saved["launch"]["dsInput"], value);
            assert!(saved["launch"].get("dsPreferNative").is_none());
            assert_eq!(serde_json::from_value::<Config>(saved).unwrap(), config);
        }
    }

    #[test]
    fn dlss_int8_defaults_to_off_and_validates_modes() {
        let mut config: Config =
            serde_json::from_str(r#"{"launch": {"dlssPreset": "K"}}"#).unwrap();
        assert_eq!(config.launch.dlss_int8, "off");
        for mode in [
            "off",
            "auto-precision",
            "auto-performance",
            "m-int8",
            "m-perf",
            "l-int8",
            "l-perf",
        ] {
            config.launch.dlss_int8 = mode.into();
            config.validate().unwrap();
        }
        config.launch.dlss_int8 = "unsupported".into();
        assert_eq!(
            config.validate().unwrap_err().to_string(),
            "Choose a supported DLSS INT8 mode"
        );
    }

    #[test]
    fn an_unreadable_config_is_backed_up_before_the_first_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher-config.json");
        fs::write(&path, b"{ not json").unwrap();
        assert!(Config::load(dir.path()).is_err());
        let config = Config::initial(dir.path());
        config.save(dir.path()).unwrap();
        assert_eq!(fs::read(dir.path().join("launcher-config.json.bak")).unwrap(), b"{ not json");
        Config::load(dir.path()).unwrap();

        // A readable file gets no backup, and a second unreadable one its own.
        config.save(dir.path()).unwrap();
        assert!(!dir.path().join("launcher-config.json.bak.1").exists());
        fs::write(&path, b"\"truncated").unwrap();
        config.save(dir.path()).unwrap();
        assert_eq!(fs::read(dir.path().join("launcher-config.json.bak.1")).unwrap(), b"\"truncated");
        assert_eq!(fs::read(dir.path().join("launcher-config.json.bak")).unwrap(), b"{ not json");
    }

    #[test]
    fn launcher_language_follows_windows_unless_explicitly_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher-config.json");
        for (json, expected) in [
            ("{}", "auto"),
            (r#"{"language":"en"}"#, "en"),
            (r#"{"language":"ar"}"#, "ar"),
            (r#"{"language":"unknown"}"#, "auto"),
        ] {
            fs::write(&path, json).unwrap();
            let config = Config::load(dir.path()).unwrap();
            assert_eq!(config.language, expected);
            assert_eq!(config.launch.game_language, "auto");
            config.validate().unwrap();
        }
    }

    #[test]
    fn loads_a_config_saved_with_a_utf8_bom() {
        // Windows PowerShell and older Notepad write UTF-8 with a byte order mark.
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            "\u{feff}{\"language\":\"de\",\"launch\":{\"console\":\"series-x\"}}",
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.language, "de");
        assert_eq!(loaded.launch.console, "series-x");
    }

    #[test]
    fn migrates_legacy_rt_off_to_hardware() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"launch": {"rt": "off"}}"#,
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.launch.rt, "hardware");
    }

    /// The programs of VIbe 2.0 in an app folder.
    fn install(app: &Path) {
        let dir = crate::bases::program_dir(app);
        fs::create_dir_all(&dir).unwrap();
        for name in local_base::PROGRAMS {
            fs::write(dir.join(name), name).unwrap();
        }
    }

    fn write(dir: &Path, json: &Value) {
        fs::write(dir.join("launcher-config.json"), serde_json::to_vec(json).unwrap()).unwrap();
    }

    fn read(dir: &Path) -> Value {
        serde_json::from_slice(&fs::read(dir.join("launcher-config.json")).unwrap()).unwrap()
    }

    #[test]
    fn a_1_0_config_moves_to_2_0_and_keeps_its_folders_and_choices() {
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path().join("app");
        install(&app);
        fs::write(app.join("VIbe.exe"), b"1.0").unwrap();
        let place = |name: &str| temp.path().join(name).to_str().unwrap().to_owned();
        let launch = serde_json::json!({
            "translationBase": "vibe", "console": "series-x", "resolution": "3840x1080", "skipIntro": false,
            "gameLanguage": "de-DE", "dlssInt8": "m-perf", "dsInput": "sdl", "ownedAddons": "ADDON0001",
            "lazyPipelines": true, "mipBias": -1.0, "prepareMode": "fast", "useMfgUnlocker": true, "mfgUnlocker": "C:\\x.dll",
        });
        let file = serde_json::json!({
            "paths": {
                "gameDir": place("game"), "VIbeExe": app.join("VIbe.exe"), "dataDir": place("data"), "cacheDir": place("cache"),
                "bindings": place("bindings.ini"), "shaderReplace": place("shaders"), "modsDir": place("mods"),
            },
            "launch": launch,
            "theme": {"preset": "paper", "colors": {"accent": "#333333"}},
            "language": "fr",
            "profile": {"id": "second", "name": "Player"},
        });
        for base in ["vibe", "", "no such base"] {
            let mut file = file.clone();
            file["launch"]["translationBase"] = base.into();
            write(temp.path(), &file);
            let config = Config::load(temp.path()).unwrap();
            config.validate().unwrap();
            assert_eq!(config.launch.translation_base, crate::bases::BASE_ID);
            assert_eq!(config.paths.app_dir, app);
            for (path, name) in [
                (&config.paths.game_dir, "game"),
                (&config.paths.data_dir, "data"),
                (&config.paths.cache_dir, "cache"),
                (&config.paths.bindings, "bindings.ini"),
                (&config.paths.mods_dir, "mods"),
            ] {
                assert_eq!(path.to_str().unwrap(), place(name));
            }
            assert_eq!((config.language.as_str(), config.profile.name.as_str()), ("fr", "Player"));
            assert_eq!((config.theme.preset.as_str(), config.theme.colors["accent"].as_str()), ("paper", "#333333"));
            // What both have comes along; a size only 1.0 has does not.
            assert_eq!((config.launch.console.as_str(), config.launch.game_language.as_str()), ("series-x", "de-DE"));
            assert_eq!((config.launch.dlss_int8.as_str(), config.launch.skip_intro), ("m-perf", false));
            assert_eq!(config.launch.owned_addons, "ADDON0001");
            assert_eq!(config.launch.resolution, DEFAULT);
            assert_eq!(config.launch.ds_input, PlayStationInput::Auto);
            // The earlier launcher finds what it had.
            let saved = read(temp.path());
            let id = if base.is_empty() { "vibe" } else { base };
            assert_eq!(saved["base_launch"][id], file["launch"]);
            assert_eq!(saved["paths"]["VIbeExe"], file["paths"]["VIbeExe"]);
            assert_eq!(saved["paths"]["shaderReplace"], file["paths"]["shaderReplace"]);
            // Once is enough.
            assert_eq!(Config::load(temp.path()).unwrap(), config);
            assert_eq!(read(temp.path()), saved);
        }
        assert_eq!(fs::read(app.join("VIbe.exe")).unwrap(), b"1.0");
        // A file older than the choice of a base is 1.0's too.
        let mut old = file.clone();
        old["launch"].as_object_mut().unwrap().remove("translationBase");
        write(temp.path(), &old);
        assert_eq!(Config::load(temp.path()).unwrap().launch.console, "series-x");
        assert_eq!(read(temp.path())["base_launch"]["vibe"], old["launch"]);
    }

    #[test]
    fn options_saved_for_2_0_come_back() {
        let temp = tempfile::tempdir().unwrap();
        let file = serde_json::json!({
            "launch": {"translationBase": "vibe", "console": "series-x", "resolution": "1920x1080"},
            "base_launch": {"vibe-2.0": {"translationBase": "vibe-2.0", "console": "series-s", "resolution": "2560x1440", "ultrawide": true}},
        });
        write(temp.path(), &file);
        let config = Config::load(temp.path()).unwrap();
        assert_eq!((config.launch.console.as_str(), config.launch.resolution.as_str()), ("series-s", "2560x1440"));
        assert!(config.launch.ultrawide);
        let saved = read(temp.path());
        assert_eq!(saved["base_launch"], serde_json::json!({"vibe": file["launch"]}));
        // With 2.0 active already, 1.0's stay where they are.
        assert_eq!(Config::load(temp.path()).unwrap(), config);
        assert_eq!(read(temp.path()), saved);
    }

    #[test]
    fn the_app_folder_is_found_without_a_1_0_program() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = ["launcher", "before", "earlier"].map(|name| temp.path().join(name));
        let [launcher, before, earlier] = &dirs;
        for dir in &dirs {
            fs::create_dir(dir).unwrap();
        }
        let paths = Paths { app_dir: before.clone(), VIbe_exe: earlier.join("VIbe.exe"), ..Paths::default() };
        // Without the programs anywhere, where it was before.
        assert_eq!(find_app_dir(&paths, Some(launcher)), *before);
        assert_eq!(find_app_dir(&Paths::default(), Some(launcher)), *launcher);
        assert_eq!(find_app_dir(&Paths::default(), None), PathBuf::new());
        // Where they are. The launcher's own folder comes first.
        for dir in [earlier, before, launcher] {
            install(dir);
            assert_eq!(find_app_dir(&paths, Some(launcher)), *dir);
        }
        assert!(!earlier.join("VIbe.exe").exists());
    }

    #[test]
    fn config_round_trips_paths_launch_and_palette() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config::initial(dir.path());
        config.launch.resolution = "2560x1440".into();
        config.launch.dstorage_cache_gb = Some(12);
        config.theme.preset = "paper".into();
        config
            .theme
            .colors
            .insert("accent".into(), "#333333".into());
        config.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).unwrap(), config);
        config
            .theme
            .colors
            .insert("accent".into(), "#xyzxyz".into());
        assert!(config.save(dir.path()).is_err());
        assert_eq!(
            Config::load(dir.path()).unwrap().theme.colors["accent"],
            "#333333"
        );
    }

    #[test]
    fn existing_subdir_finds_portable_folders_only_when_present() {
        let install = tempfile::tempdir().unwrap();
        fs::create_dir(install.path().join("cache")).unwrap();
        fs::write(install.path().join("data"), b"").unwrap();

        assert_eq!(
            existing_subdir(install.path(), "cache"),
            Some(install.path().join("cache"))
        );
        assert_eq!(
            existing_subdir(install.path(), "data"),
            None,
            "a file is not a folder"
        );
        assert_eq!(existing_subdir(install.path(), "missing"), None);
        assert_eq!(
            existing_subdir(Path::new(""), "src"),
            None,
            "an unset directory never resolves against the working directory"
        );
    }
}
