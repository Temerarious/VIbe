//! What the launcher runs: VIbe 2.0. Its own programs lie in `bases/vibe-2.0/`
//! in the app folder and make the rest there, on this PC and from the player's
//! own copy of the title (`crate::local_base`).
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
    app.join("bases").join(BASE_ID)
}

/// Its folder in the cache folder.
pub fn cache_dir(cache: &Path) -> PathBuf {
    cache.join("bases").join(BASE_ID)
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
    fn the_runtimes_it_loads_are_all_there_are() {
        let known: Vec<_> = crate::runtimes::list(None).iter().map(|package| package.id).collect();
        assert_eq!(known.len(), RUNTIMES.len());
        assert!(RUNTIMES.iter().all(|id| known.contains(id)), "{known:?}");
    }
}
