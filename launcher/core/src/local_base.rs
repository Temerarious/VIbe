//! Making and starting VIbe 2.0. Its programs lie in `bases/vibe-2.0/` in the
//! app folder, and what it plays with is made there, on this PC and from the
//! player's own copy of the title. Setup does that; Play starts what was made.
//!
//! Its saves and settings are in a folder of its own within the profile's
//! (`settings::base_data_dir`). The first time it is played it gets a copy of
//! VIbe 1.0's saves, if there are any; what is 1.0's is only ever read.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::UNIX_EPOCH,
};

use anyhow::{Context, Result, ensure};

use crate::{
    bases::{self, Method},
    config::{self, Config},
    process::command,
    save_import::{copy_tree, plain_dir, story_slots, title_id},
    settings,
};

/// The base's own programs: they make the rest.
const MAKER: &str = "VIbe-maker.exe";
const PACKER: &str = "shadermaker.exe";
const LIBRARY: &str = "VIbe_runtime.dll";
pub const PROGRAMS: [&str; 3] = [MAKER, PACKER, LIBRARY];
/// Those of the Translation method: the program that runs the title, and the
/// one that makes the shaders with rays.
pub const TRANSLATION_PROGRAMS: [&str; 2] = [TRANSLATOR, PACKER];
/// What it is called in a release: launchers up to 2.0.1 take none that has a
/// "VIbe.exe". Setup copies it to that name, by which Windows and the graphics
/// driver keep their settings for the title.
const TRANSLATOR: &str = "VIbe-translation.exe";
/// The folder of what the second one makes.
const SHADERS: &str = "shader-replace";
/// What they make.
pub const PROGRAM: &str = "VIbe.exe";
const PACK: &str = "render.pack";
const CORE: &str = "D3D12/D3D12Core.dll";
/// Says what the rest was made with and from. Written last.
const MADE: &str = "made.json";

/// Tells the programs that they are Native 2.0's: the fixes on trial are in.
const SECOND: &str = "VIbe_NATIVE_2";
/// Where the program finds its pack, if not beside itself.
const OWN_PACK: &str = "VIbe_PC_RENDER_PACK";

/// One thing setup does.
pub struct Step {
    pub message: &'static str,
    pub command: Command,
}

/// The own programs of the method in use.
pub fn programs() -> &'static [&'static str] {
    match bases::method() {
        Method::Native | Method::Native2 => &PROGRAMS,
        Method::Translation => &TRANSLATION_PROGRAMS,
    }
}

/// The folder of the programs of the method in use, whose folder is `dir`. Native 2.0 runs Native's (`bases::run_dir`);
/// only the pack is its own.
fn home(dir: &Path) -> PathBuf {
    if bases::method() == Method::Native2 { dir.with_file_name(bases::BASE_ID) } else { dir.to_owned() }
}

/// Whether the base's own programs are there.
pub fn available(dir: &Path) -> bool {
    let home = home(dir);
    programs().iter().all(|name| home.join(name).is_file())
}

/// The programs and the title as they are now: another build of either has to
/// be set up again.
fn sources(dir: &Path, game_dir: &Path) -> Option<String> {
    let title = config::title_exe(game_dir)?;
    let home = home(dir);
    let files = programs().iter().map(|name| home.join(name)).chain([title]).collect::<Vec<_>>();
    let mut all = Vec::new();
    for file in &files {
        let meta = fs::metadata(file).ok()?;
        let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
        all.push((meta.len(), modified));
    }
    serde_json::to_string(&all).ok()
}

/// The files that are there once all is made.
fn made(dir: &Path) -> [PathBuf; 3] {
    let home = home(dir);
    let shaders = match bases::method() {
        Method::Native | Method::Native2 => PACK,
        Method::Translation => "shader-replace/made.txt",
    };
    [home.join(PROGRAM), dir.join(shaders), home.join(CORE)]
}

/// Whether everything is made, and from what is there now.
pub fn ready(dir: &Path, game_dir: &Path) -> bool {
    available(dir)
        && made(dir).iter().all(|file| file.is_file())
        && sources(dir, game_dir).is_some_and(|now| fs::read_to_string(dir.join(MADE)).is_ok_and(|then| then == now))
}

/// Setup's steps. What is there already they leave alone, so one that was
/// stopped goes on where it was.
pub fn setup(config: &Config, root: &Path, dir: &Path, cache: &Path) -> Result<Vec<Step>> {
    // (A launcher up to 2.0.1 that updates itself does not know the Translation method's files and leaves them out.)
    ensure!(
        available(dir) || bases::method() != Method::Translation,
        "The files of the Translation method are missing. Run VIbe-Setup.exe of this version once: your settings and saves stay."
    );
    ensure!(available(dir), "VIbe's own programs are missing. Run the VIbe setup again.");
    let game = &config.paths.game_dir;
    config::validate_path("gameDir", game)?;
    let title = config::title_exe(game).context("The game folder has no program in it.")?;
    // Its programs take Microsoft's runtime from beside themselves only.
    let shared = crate::runtimes::list(Some(root));
    ensure!(
        shared.iter().any(|package| package.id == "agility" && package.verified()),
        "VIbe needs the Direct3D 12 Agility SDK. Install it in Download manager -> Runtimes first."
    );
    let home = home(dir);
    copy_folder_files(&root.join("D3D12"), &home.join("D3D12"))?;
    fs::create_dir_all(dir).with_context(|| format!("Creating {}", dir.display()))?;
    fs::create_dir_all(cache).context("Creating the shader cache directory")?;
    let _ = fs::remove_file(dir.join(MADE));

    if bases::method() == Method::Translation {
        let mut rays = tool(dir, PACKER);
        rays.arg("translation").arg(game).arg(dir.join(SHADERS));
        fs::copy(dir.join(TRANSLATOR), dir.join(PROGRAM)).with_context(|| format!("Writing {PROGRAM}"))?;
        let mut others = tool(dir, PROGRAM);
        others.arg("prepare-shaders").arg(game).args(["--console", &config.launch.console]).env("VIbe_CACHE_DIR", cache).env("VIbe_SHADER_REPLACE", dir.join(SHADERS));
        others.env("VIbe_GAME_DIR", game).env("VIbe_LOG", "info").env("NO_COLOR", "1");
        return Ok(vec![
            Step { message: "Making the ray-tracing shaders from your copy of the game", command: rays },
            Step { message: "Translating the other shaders from your copy of the game", command: others },
        ]);
    }
    let mut program = tool(&home, MAKER);
    program.arg("pc-program").arg(title).arg(home.join(PROGRAM)).arg("VIbe-2.0");
    let mut pack = tool(&home, PACKER);
    pack.arg("make").arg(game).arg(dir.join(PACK)).arg("--cache").arg(cache);
    // (The program is the same one with the fixes and without: they are made while it starts.)
    if bases::method() == Method::Native2 {
        pack.env(SECOND, "1");
    }
    Ok(vec![
        Step { message: "Making the program from your copy of the game", command: program },
        Step { message: "Making the shaders from your copy of the game", command: pack },
    ])
}

/// Setup got to its end.
pub fn finish(config: &Config, dir: &Path) -> Result<()> {
    let now = sources(dir, &config.paths.game_dir).context("The game folder has no program in it.")?;
    settings::atomic_write(&dir.join(MADE), now.as_bytes())
}

/// Removes what setup made. The base's own programs stay, so that it can be
/// set up again; saves, settings and the cache are elsewhere.
pub fn unmake(dir: &Path) -> Result<()> {
    let own = programs();
    let made = [MADE, PROGRAM, PACK, "render.pack.txt", "render.pack.log"];
    for name in made.into_iter().filter(|name| !own.contains(name)) {
        match fs::remove_file(dir.join(name)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(error).with_context(|| format!("Removing {name}"));
            }
            _ => {}
        }
    }
    for name in ["render.making", SHADERS, "D3D12"] {
        if plain_dir(&dir.join(name)) {
            fs::remove_dir_all(dir.join(name)).with_context(|| format!("Removing {name}"))?;
        }
    }
    Ok(())
}

fn tool(dir: &Path, name: &str) -> Command {
    let mut command = command(dir.join(name));
    command.current_dir(dir);
    clear_env(&mut command);
    command
}

/// None of the launcher's own `VIbe_*` variables reach the title: only what the
/// settings say counts.
pub fn clear_env(command: &mut Command) {
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_ascii_uppercase().starts_with("VIBE_") {
            command.env_remove(key);
        }
    }
}

/// The shared runtimes that are there. (A folder is left out unless the files
/// the title loads from it are in it.)
pub struct Runtimes {
    pub dlss: PathBuf,
    pub streamline: Option<PathBuf>,
    pub fsr: Option<PathBuf>,
    pub xess: Option<PathBuf>,
}

/// What VIbe 2.0 is told besides the settings: the console and the runtimes.
pub fn play_env(config: &Config, saved: &settings::Values, runtimes: &Runtimes) -> Vec<(&'static str, OsString)> {
    let mut all: Vec<(&'static str, OsString)> = Vec::new();
    if bases::method() == Method::Native2 {
        all.push((SECOND, "1".into()));
        all.push((OWN_PACK, bases::program_dir(&config.paths.app_dir).join(PACK).into()));
    }
    if config.launch.console == "series-s" {
        all.push(("VIbe_CONSOLE", "series-s".into()));
        // That console's own size; without one it would take the screen's.
        if config.launch.resolution == settings::DEFAULT {
            all.push(("VIbe_RESOLUTION", "1920x1080".into()));
        }
    }
    let dlss = &runtimes.dlss;
    if dlss.join("nvngx_dlss.dll").is_file() {
        all.push(("VIbe_PC_DLSS", "1".into()));
    }
    // It has to know this one before it reads its settings.
    if dlss.join("nvngx_dlssd.dll").is_file() {
        let on = saved.get("ray_reconstruction").is_some_and(|value| value == "on");
        all.push(("VIbe_RR", if on { "on" } else { "off" }.into()));
    }
    if let Some(dir) = &runtimes.fsr {
        all.push(("VIbe_PC_FSR_PATH", dir.into()));
    }
    if let Some(dir) = &runtimes.xess {
        all.push(("VIbe_PC_XESS_PATH", dir.into()));
    }
    if let Some(dir) = &runtimes.streamline {
        all.push(("VIbe_PC_STREAMLINE", "1".into()));
        all.push(("VIbe_PC_STREAMLINE_PATH", dir.into()));
        if int8_generates(config, saved, || crate::recommend::rtx_series(&crate::hardware::detect())) {
            all.push(("VIbe_DLSS_INT8_FG", "1".into()));
        }
    }
    if config.launch.dstorage_cache_gb.is_none() {
        all.push(("VIbe_DSTORAGE_CACHE_GB", "15".into()));
    }
    all
}

/// Whether the INT8 package is to do frame generation too: on RTX 20 and 30, whose driver offers none of its own, when
/// the player has turned on both.
fn int8_generates(config: &Config, saved: &settings::Values, series: impl FnOnce() -> Option<u32>) -> bool {
    let generates = saved.get("frame_generation").is_some_and(|value| matches!(value.as_str(), "2x" | "3x" | "4x"));
    // (Auto tries DLSS first on these cards, whatever the upscaler is.)
    let ours = saved.get("frame_generator").is_none_or(|maker| matches!(maker.as_str(), "auto" | "dlss" | settings::DEFAULT));
    generates && ours && config.launch.dlss_int8 != "off" && matches!(series(), Some(20 | 30))
}

/// Copies what lies directly in a folder of ours.
fn copy_folder_files(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("Creating {}", to.display()))?;
    for entry in fs::read_dir(from).with_context(|| format!("Reading {}", from.display()))? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let meta = entry.metadata()?;
        if meta.is_file() && !fs::metadata(&target).is_ok_and(|there| there.len() == meta.len() && there.modified().ok() == meta.modified().ok()) {
            fs::copy(entry.path(), &target).with_context(|| format!("Writing {}", target.display()))?;
        }
    }
    Ok(())
}

fn has_files(dir: &Path) -> bool {
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                pending.push(entry.path());
            } else {
                return true;
            }
        }
    }
    false
}

/// The first time a profile is played with a method it gets a copy of its saves
/// from the other one or from VIbe 1.0
/// and of what the title keeps beside them. How many saves; none if it has its
/// own already or 1.0 has none.
pub fn first_saves(profile: &Path) -> Result<usize> {
    let to = settings::base_data_dir(profile).join(title_id());
    let earlier = profile.join(title_id());
    let of = |id: &str| profile.join("bases").join(id).join(title_id());
    // The other method's are the newer ones for who comes from it.
    let places = match bases::method() {
        Method::Native => vec![earlier, of(bases::TRANSLATION_ID)],
        Method::Native2 => vec![of(bases::BASE_ID), of(bases::TRANSLATION_ID), earlier],
        Method::Translation => vec![of(bases::BASE_ID), earlier],
    };
    let slots = |from: &PathBuf| story_slots(&from.join("saves")).0;
    let Some(from) = places.into_iter().find(|from| slots(from) > 0) else { return Ok(0) };
    let count = slots(&from);
    if from == to || count == 0 || has_files(&to.join("saves")) {
        return Ok(0);
    }
    fs::create_dir_all(&to).with_context(|| format!("Creating {}", to.display()))?;
    // All of it is copied before any of it takes its place, and the saves come
    // last: they say that this was done.
    let staging = tempfile::tempdir_in(&to)?;
    let mut parts: Vec<(PathBuf, PathBuf)> = Vec::new();
    for name in ["storage", "saves"] {
        if plain_dir(&from.join(name)) && !has_files(&to.join(name)) {
            copy_tree(&from.join(name), &staging.path().join(name)).context("Copying your earlier saves")?;
            parts.push((staging.path().join(name), to.join(name)));
        }
    }
    for (staged, place) in parts {
        // (There is no file in it, see above.)
        if place.is_dir() {
            fs::remove_dir_all(&place).with_context(|| format!("Replacing {}", place.display()))?;
        }
        fs::rename(&staged, &place).with_context(|| format!("Writing {}", place.display()))?;
    }
    Ok(count)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        bases::program_dir,
        save_import::save_layout::{container_dir, manifest},
    };

    /// An app folder with VIbe's programs, set up if `made`, and a title. There is
    /// no program of VIbe 1.0 in it.
    pub(crate) fn installed(temp: &Path, made: bool) -> (Config, PathBuf, PathBuf) {
        let root = temp.join("app");
        let dir = program_dir(&root);
        let game = temp.join("game");
        fs::create_dir_all(dir.join("D3D12")).unwrap();
        fs::create_dir_all(&game).unwrap();
        for name in PROGRAMS {
            fs::write(dir.join(name), name).unwrap();
        }
        fs::write(game.join("title.exe"), b"exe").unwrap();
        let mut config = Config::default();
        config.paths.app_dir = root.clone();
        config.paths.game_dir = game;
        config.paths.data_dir = temp.join("data");
        config.paths.cache_dir = temp.join("cache");
        if made {
            for name in [PROGRAM, PACK, CORE] {
                fs::write(dir.join(name), name).unwrap();
            }
            finish(&config, &dir).unwrap();
        }
        (config, root, dir)
    }

    fn save(data: &Path, body: &[u8]) -> PathBuf {
        let provider = data.join(title_id()).join("saves").join("player/title");
        let version = container_dir(&provider, "SARC0000").join("v3");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("0"), body).unwrap();
        fs::write(version.join("manifest"), manifest("SARC0000", "A test save", &["save"])).unwrap();
        version.join("0")
    }

    #[test]
    fn setup_is_wanted_again_only_for_another_build_of_the_base_or_the_title() {
        let temp = tempfile::tempdir().unwrap();
        let (config, _, dir) = installed(temp.path(), false);
        let game = config.paths.game_dir.clone();
        assert!(available(&dir) && !ready(&dir, &game));
        let (_, _, dir) = installed(temp.path(), true);
        assert!(ready(&dir, &game));
        fs::write(dir.join(LIBRARY), b"a newer build of it").unwrap();
        assert!(!ready(&dir, &game));
        finish(&config, &dir).unwrap();
        fs::write(game.join("title.exe"), b"another title").unwrap();
        assert!(!ready(&dir, &game));
        // Removing it leaves what is needed to set it up again.
        fs::write(dir.join("notes.txt"), b"mine").unwrap();
        unmake(&dir).unwrap();
        assert!(available(&dir) && !dir.join(PROGRAM).exists() && !dir.join(PACK).exists());
        assert!(dir.join("notes.txt").is_file());
        unmake(&dir).unwrap();
    }

    #[test]
    fn translation_makes_its_shaders_and_keeps_its_program() {
        let temp = tempfile::tempdir().unwrap();
        let (mut config, _, _) = installed(temp.path(), false);
        config.launch.translation_base = bases::TRANSLATION_ID.into();
        bases::choose(&config);
        let dir = program_dir(&config.paths.app_dir);
        let game = config.paths.game_dir.clone();
        assert!(!available(&dir));
        fs::create_dir_all(dir.join(SHADERS)).unwrap();
        fs::create_dir_all(dir.join("D3D12")).unwrap();
        for file in TRANSLATION_PROGRAMS.map(|name| dir.join(name)).iter().chain(&made(&dir)) {
            fs::write(file, b"made").unwrap();
        }
        assert!(available(&dir) && !ready(&dir, &game));
        finish(&config, &dir).unwrap();
        assert!(ready(&dir, &game));
        unmake(&dir).unwrap();
        assert!(available(&dir) && !dir.join(PROGRAM).exists() && !dir.join(SHADERS).exists() && !ready(&dir, &game));
    }

    #[test]
    fn native_2_runs_natives_program_with_a_pack_of_its_own() {
        let temp = tempfile::tempdir().unwrap();
        let (mut config, root, native) = installed(temp.path(), true);
        let game = config.paths.game_dir.clone();
        let before = fs::read(native.join(PACK)).unwrap();
        config.launch.translation_base = bases::NATIVE_2_ID.into();
        bases::choose(&config);
        let dir = program_dir(&root);
        assert!(dir != native && available(&dir) && !ready(&dir, &game));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(PACK), b"its own").unwrap();
        finish(&config, &dir).unwrap();
        assert!(ready(&dir, &game));
        // Mods and controls are where the program is.
        assert_eq!(bases::run_dir(&root), native);
        let runtimes = Runtimes { dlss: PathBuf::new(), streamline: None, fsr: None, xess: None };
        let told = || play_env(&config, &settings::Values::default(), &runtimes).iter().any(|(name, _)| *name == SECOND);
        assert!(told());
        let all = play_env(&config, &settings::Values::default(), &runtimes);
        assert!(all.iter().any(|(name, value)| *name == OWN_PACK && Path::new(value) == dir.join(PACK)));
        // An update of Native's programs is one of these too.
        fs::write(native.join(LIBRARY), b"a newer build of it").unwrap();
        assert!(!ready(&dir, &game));
        unmake(&dir).unwrap();
        assert!(!dir.join(PACK).exists() && available(&dir));
        assert_eq!(fs::read(native.join(PACK)).unwrap(), before, "Native's stay");
        assert!(native.join(PROGRAM).is_file() && native.join(CORE).is_file());
        bases::choose(&Config::default());
        assert!(!told());
    }

    #[test]
    fn setup_needs_microsofts_runtime() {
        let temp = tempfile::tempdir().unwrap();
        let (config, root, dir) = installed(temp.path(), false);
        let error = setup(&config, &root, &dir, &temp.path().join("cache")).err().unwrap().to_string();
        assert!(error.contains("Agility"), "{error}");
    }

    #[test]
    fn the_first_start_copies_vibes_saves_and_never_again() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path();
        // Nothing to copy: nothing is made.
        assert_eq!(first_saves(data).unwrap(), 0);
        assert!(!data.join("bases").exists());
        let theirs = save(data, b"first");
        fs::create_dir_all(data.join(title_id()).join("storage")).unwrap();
        fs::write(data.join(title_id()).join("storage/kept"), b"kept").unwrap();
        // The title may have made empty folders.
        let own = settings::base_data_dir(data);
        fs::create_dir_all(own.join(title_id()).join("saves/player")).unwrap();
        assert_eq!(first_saves(data).unwrap(), 1);
        let ours = own.join(theirs.strip_prefix(data).unwrap());
        assert_eq!(fs::read(&ours).unwrap(), b"first");
        assert_eq!(fs::read(own.join(title_id()).join("storage/kept")).unwrap(), b"kept");
        assert_eq!(fs::read(&theirs).unwrap(), b"first");
        // From then on neither changes the other.
        fs::write(&theirs, b"played on in VIbe").unwrap();
        assert_eq!(first_saves(data).unwrap(), 0);
        assert_eq!(fs::read(&ours).unwrap(), b"first");
        // No half copy stays behind.
        assert_eq!(fs::read_dir(own.join(title_id())).unwrap().count(), 2);
    }

    #[test]
    fn the_int8_package_generates_frames_only_where_the_card_needs_it() {
        let mut config = Config::default();
        config.launch.dlss_int8 = "m-perf".into();
        let with = |rate: &str| settings::Values::from([("frame_generation".to_owned(), rate.to_owned())]);
        for series in [20, 30] {
            assert!(int8_generates(&config, &with("2x"), || Some(series)));
        }
        for series in [Some(40), Some(50), None] {
            assert!(!int8_generates(&config, &with("2x"), || series));
        }
        assert!(!int8_generates(&config, &with("off"), || Some(30)));
        assert!(!int8_generates(&config, &settings::Values::default(), || Some(30)));
        // Not where another maker's makes them.
        for (key, maker, ours) in [
            ("frame_generator", "fsr", false),
            ("frame_generator", "xess", false),
            ("frame_generator", "auto", true),
            ("frame_generator", "dlss", true),
            ("upscaler", "xess", true),
            ("upscaler", "dlss", true),
        ] {
            let mut saved = with("2x");
            saved.insert(key.into(), maker.into());
            assert_eq!(int8_generates(&config, &saved, || Some(30)), ours, "{key} {maker}");
        }
        config.launch.dlss_int8 = "off".into();
        assert!(!int8_generates(&config, &with("2x"), || Some(30)));
    }
}
