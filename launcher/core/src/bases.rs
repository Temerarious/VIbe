//! What the launcher runs. There are two ways to draw the title, and the player
//! chooses one ([`Method`]). The own programs of each lie in a folder of their
//! own, `bases/<id>/` in the app folder, and make the rest there, on this PC and
//! from the player's own copy of the title (`crate::local_base`).
//!
//! It shares the launcher's verified runtimes (`D3D12/`, `dlss/`, `dlss-int8/`,
//! `streamline/`, `fsr/`, `xess/`) in the app folder. Mods, saves, settings and
//! the cache are in folders of its own: an install of VIbe 1.0 in the same app
//! folder stays as it is.

use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use serde::Serialize;

use crate::{config::Config, local_base};

pub const BASE_ID: &str = "vibe-2.0";
pub const TRANSLATION_ID: &str = "translation";
/// Native with the fixes that are on trial. It runs Native's program, with a pack of its own.
pub const NATIVE_2_ID: &str = "native-2.0";

/// How the title is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// All its shaders are made into the PC's own beforehand, and a PC program
    /// draws with them (VIbe 2.0).
    Native,
    /// The same with the fixes on trial (`VIbe_NATIVE_2=1`): a pack, a cache, saves,
    /// settings and launch options of its own. The program, and with it the mods
    /// and the controls, are Native's (`run_dir`).
    Native2,
    /// Its graphics commands are translated while it runs, and its shaders as
    /// they come (VIbe 1.0's way). None of them comes with VIbe.
    Translation,
}

impl Method {
    /// As `launch.translationBase` names it. Anything else is Native.
    pub fn named(id: &str) -> Self {
        match id {
            TRANSLATION_ID => Self::Translation,
            NATIVE_2_ID => Self::Native2,
            _ => Self::Native,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Native => BASE_ID,
            Self::Native2 => NATIVE_2_ID,
            Self::Translation => TRANSLATION_ID,
        }
    }
}

// (Each test has a choice of its own: they run side by side.)
#[cfg(not(test))]
static CHOSEN: std::sync::Mutex<Method> = std::sync::Mutex::new(Method::Native);
#[cfg(test)]
thread_local!(static CHOSEN: std::cell::Cell<Method> = const { std::cell::Cell::new(Method::Native) });

/// The method in use: the one of the config that was last read, saved or
/// started. All folders and settings here are that one's.
pub fn method() -> Method {
    #[cfg(not(test))]
    return *CHOSEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    #[cfg(test)]
    return CHOSEN.get();
}

pub fn choose(config: &Config) {
    let method = Method::named(&config.launch.translation_base);
    #[cfg(not(test))]
    {
        *CHOSEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = method;
    }
    #[cfg(test)]
    CHOSEN.set(method);
}
/// VIbe 1.0, as configs of earlier launchers call it.
pub const EARLIER_ID: &str = "vibe";

/// The shared runtimes (`crate::runtimes`) it loads.
pub const RUNTIMES: &[&str] = &["agility", "dlss", "dlss-rr", "dlss-int8", "streamline", "fsr", "xess"];

/// What the page shows of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseSettings {
    /// Its saves and settings, within the profile's data folder.
    data_folder: PathBuf,
    definitions: Vec<crate::settings::Definition>,
    runtimes: &'static [&'static str],
}

pub fn settings() -> BaseSettings {
    BaseSettings {
        data_folder: crate::settings::base_data_dir(Path::new("")),
        definitions: crate::settings::definitions(),
        runtimes: RUNTIMES,
    }
}

/// Its folder in the app folder.
pub fn program_dir(app: &Path) -> PathBuf {
    app.join("bases").join(method().id())
}

/// The folder of the program that runs the title: mods, their loaders and `bindings.ini` lie there too. Native 2.0 has
/// Native's, so what is installed for one is there for both.
pub fn run_dir(app: &Path) -> PathBuf {
    if method() == Method::Native2 { app.join("bases").join(BASE_ID) } else { program_dir(app) }
}

/// Its folder in the cache folder.
pub fn cache_dir(cache: &Path) -> PathBuf {
    cache.join("bases").join(method().id())
}

/// The app folder, once the programs that came with the launcher are in it.
pub fn app_dir(config: &Config) -> Result<PathBuf> {
    let app = &config.paths.app_dir;
    ensure!(
        app.is_absolute() && local_base::available(&program_dir(app)),
        "VIbe's own programs are missing. Run the VIbe setup again."
    );
    Ok(app.clone())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseView {
    /// The programs that came with the launcher are there.
    pub available: bool,
    /// The program and the shaders are made, for the title as it is now.
    pub ready: bool,
    pub folder: PathBuf,
}

pub fn view(config: &Config) -> BaseView {
    let folder = program_dir(&config.paths.app_dir);
    BaseView {
        available: app_dir(config).is_ok(),
        ready: local_base::ready(&folder, &config.paths.game_dir),
        folder,
    }
}

/// Removes what was made on this PC. It can be made again.
pub fn remove(config: &Config) -> Result<BaseView> {
    local_base::unmake(&program_dir(&app_dir(config)?))?;
    Ok(view(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_offered_once_its_programs_are_there() {
        let temp = tempfile::tempdir().unwrap();
        let missing = view(&Config::default());
        assert!(!missing.available && !missing.ready);
        assert!(remove(&Config::default()).unwrap_err().to_string().contains("Run the VIbe setup again"));
        let (config, ..) = local_base::tests::installed(temp.path(), false);
        assert!(view(&config).available && !view(&config).ready);
        let (config, root, _) = local_base::tests::installed(temp.path(), true);
        assert!(view(&config).ready);
        // No program of VIbe 1.0 is needed for any of it.
        assert!(!root.join("VIbe.exe").exists());
        // Removing what was made keeps its programs.
        let after = remove(&config).unwrap();
        assert!(after.available && !after.ready);
    }

    #[test]
    fn each_method_has_its_own_folders_and_settings() {
        let mut config = Config::default();
        let all = || {
            let at = Path::new("x");
            (program_dir(at), cache_dir(at), crate::settings::base_data_dir(at), crate::settings::definitions().len())
        };
        let native = all();
        config.launch.translation_base = TRANSLATION_ID.into();
        choose(&config);
        let translation = all();
        assert!(native.0 != translation.0 && native.1 != translation.1 && native.2 != translation.2 && native.3 != translation.3);
        assert!(translation.0.ends_with(TRANSLATION_ID));
        config.launch.translation_base = NATIVE_2_ID.into();
        choose(&config);
        let second = all();
        for other in [&native, &translation] {
            assert!(second.0 != other.0 && second.1 != other.1 && second.2 != other.2);
        }
        assert!(second.0.ends_with(NATIVE_2_ID) && second.3 > native.3, "it has all of Native's options and more");
        config.launch.translation_base = "no such method".into();
        choose(&config);
        assert_eq!(all(), native);
    }

    #[test]
    fn the_runtimes_it_loads_are_all_there_are() {
        let known: Vec<_> = crate::runtimes::list(None).iter().map(|package| package.id).collect();
        assert_eq!(known.len(), RUNTIMES.len());
        assert!(RUNTIMES.iter().all(|id| known.contains(id)), "{known:?}");
    }
}
