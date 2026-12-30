//! Tools > OceanBridge: inspects an OceanBridge installation under VISE's
//! plugins folder, reads and edits its main settings (`ocean_bridge.ini` and
//! optional `ls_map.ini`), reads its build manifest, and can launch the
//! standalone OceanBridge builder window.
//!
//! OceanBridge itself does not depend on the VIbe folder and defaults to its
//! own standalone window when used outside the VIbe launcher.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::{config::Config, settings::atomic_write, store};

/// OceanBridge's id in the store.
pub const ID: &str = "oceanbridge";

const INI_NAME: &str = "ocean_bridge.ini";
const MAP_INI_NAME: &str = "ls_map.ini";
const MANIFEST_NAME: &str = "oceanbridge_manifest.json";

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SettingKind {
    Toggle { on: String, off: String },
    Number { min: Option<f64>, max: Option<f64>, step: Option<f64> },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingItem {
    pub file: String,
    pub group: String,
    pub section: String,
    pub key: String,
    pub label: String,
    pub detail: String,
    pub value: String,
    pub default: String,
    pub kind: SettingKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestSummary {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub version: String,
    #[serde(default, alias = "built_at")]
    pub built_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub installed: bool,
    pub folder: Option<String>,
    pub builder_available: bool,
    pub manifest: Option<ManifestSummary>,
    pub settings: Vec<SettingItem>,
}

struct SettingSpec {
    file: &'static str,
    group: &'static str,
    section: &'static str,
    key: &'static str,
    label: &'static str,
    detail: &'static str,
    default: &'static str,
    kind: SpecKind,
}

enum SpecKind {
    Toggle,
    Number { min: f64, max: f64, step: f64 },
}

const BRIDGE_SPECS: &[SettingSpec] = &[
    SettingSpec {
        file: INI_NAME,
        group: "Bridge & Streaming",
        section: "bridge",
        key: "clearance_z",
        label: "Bridge clearance height (m)",
        detail: "Peak height of the main bridge span above sea level so large vessels pass underneath.",
        default: "78.0",
        kind: SpecKind::Number { min: 30.0, max: 150.0, step: 2.0 },
    },
    SettingSpec {
        file: INI_NAME,
        group: "Bridge & Streaming",
        section: "bridge",
        key: "ramp_length",
        label: "Approach ramp length (m)",
        detail: "Length of the rising and descending approach ramps at both ends of the bridge.",
        default: "2400.0",
        kind: SpecKind::Number { min: 600.0, max: 4000.0, step: 100.0 },
    },
    SettingSpec {
        file: INI_NAME,
        group: "Bridge & Streaming",
        section: "bridge",
        key: "pylon_spacing",
        label: "Support pylon spacing (m)",
        detail: "Distance between structural bridge piers along the ocean crossing.",
        default: "280.0",
        kind: SpecKind::Number { min: 100.0, max: 600.0, step: 20.0 },
    },
    SettingSpec {
        file: INI_NAME,
        group: "Bridge & Streaming",
        section: "bridge",
        key: "stream_radius",
        label: "Bridge streaming radius (m)",
        detail: "Distance at which bridge deck and pier segments load around the player.",
        default: "650.0",
        kind: SpecKind::Number { min: 250.0, max: 1500.0, step: 50.0 },
    },
    SettingSpec {
        file: INI_NAME,
        group: "Bridge & Streaming",
        section: "bridge",
        key: "despawn_radius",
        label: "Bridge despawn radius (m)",
        detail: "Distance at which loaded bridge segments unload behind the player.",
        default: "900.0",
        kind: SpecKind::Number { min: 400.0, max: 2000.0, step: 50.0 },
    },
    SettingSpec {
        file: INI_NAME,
        group: "Bridge & Streaming",
        section: "bridge",
        key: "lod_distance",
        label: "LOD draw distance (m)",
        detail: "Maximum visibility distance for distant bridge and island geometry.",
        default: "1200",
        kind: SpecKind::Number { min: 400.0, max: 3000.0, step: 100.0 },
    },
    SettingSpec {
        file: INI_NAME,
        group: "Gameplay & Testing",
        section: "bridge",
        key: "guard_oob_vehicles",
        label: "Protect vehicles past world border",
        detail: "Keeps vehicles intact and drivable when crossing past the original map boundary.",
        default: "1",
        kind: SpecKind::Toggle,
    },
    SettingSpec {
        file: INI_NAME,
        group: "Gameplay & Testing",
        section: "bridge",
        key: "enable_test_hotkeys",
        label: "Enable quick-warp hotkeys",
        detail: "Allows numpad warp hotkeys to jump to the bridge start, middle, and far shore.",
        default: "1",
        kind: SpecKind::Toggle,
    },
    SettingSpec {
        file: INI_NAME,
        group: "Gameplay & Testing",
        section: "bridge",
        key: "god_mode_testing",
        label: "Testing invulnerability",
        detail: "Keeps the player invulnerable while inspecting the bridge and connected island.",
        default: "0",
        kind: SpecKind::Toggle,
    },
    SettingSpec {
        file: INI_NAME,
        group: "Gameplay & Testing",
        section: "bridge",
        key: "stock_bridge",
        label: "Use stock deck fallback",
        detail: "Switches the bridge deck to the built-in fallback mesh for troubleshooting.",
        default: "0",
        kind: SpecKind::Toggle,
    },
];

const MAP_SPECS: &[SettingSpec] = &[SettingSpec {
    file: MAP_INI_NAME,
    group: "Pause Map & Minimap",
    section: "",
    key: "rows_north",
    label: "Northern map tile rows",
    detail: "Extra pause-map and minimap tile rows reserved for the connected island.",
    default: "6",
    kind: SpecKind::Number { min: 0.0, max: 16.0, step: 1.0 },
}];

fn is_ocean_bridge_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "oceanbridge"
        || lower == "ocean-bridge"
        || lower.ends_with("-ocean-bridge")
        || lower.ends_with("_ocean_bridge")
}

/// Locates an OceanBridge plugin folder inside `plugins`, if installed.
fn find_install_in(plugins: &Path) -> Option<(PathBuf, bool)> {
    if !plugins.is_dir() {
        return None;
    }
    let mut found_dir: Option<PathBuf> = None;
    let mut has_asi = false;
    if let Ok(entries) = fs::read_dir(plugins) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if path.is_dir() && is_ocean_bridge_name(&name) {
                found_dir = Some(path);
            } else if path.is_file() {
                let lower = name.to_ascii_lowercase();
                if let Some(stem) = lower.strip_suffix(".asi") {
                    if is_ocean_bridge_name(stem) {
                        has_asi = true;
                    }
                }
            }
        }
    }
    if let Some(dir) = found_dir {
        return Some((dir, true));
    }
    if has_asi {
        return Some((plugins.join("ocean-bridge"), true));
    }
    None
}

fn find_builder(folder: &Path) -> Option<PathBuf> {
    let candidates = [
        folder.join("OceanBridgeBuilder.exe"),
        folder.join("builder").join("OceanBridgeBuilder.exe"),
        folder.join("oceanbridge_builder.py"),
        folder.join("builder").join("oceanbridge_builder.py"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn find_map_ini(plugins: &Path, folder: &Path) -> Option<PathBuf> {
    let in_folder = folder.join(MAP_INI_NAME);
    if in_folder.is_file() {
        return Some(in_folder);
    }
    let in_plugins = plugins.join(MAP_INI_NAME);
    if in_plugins.is_file() {
        return Some(in_plugins);
    }
    None
}

fn parse_ini(text: &str) -> HashMap<(String, String), String> {
    let mut map = HashMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_owned();
            map.insert((section.clone(), key), val);
        }
    }
    map
}

/// Replaces `key=value` under `[section]` while preserving comments and other keys.
/// If the key or section is missing, appends it cleanly.
fn update_ini_text(text: &str, target_section: &str, target_key: &str, new_value: &str) -> String {
    let want_sec = target_section.trim().to_ascii_lowercase();
    let want_key = target_key.trim().to_ascii_lowercase();
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };

    let mut out: Vec<String> = Vec::new();
    let mut cur_sec = String::new();
    let mut replaced = false;
    let mut saw_section = want_sec.is_empty();
    let mut insert_at: Option<usize> = None;

    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if !replaced && cur_sec == want_sec && !want_sec.is_empty() {
                insert_at = Some(out.len());
            }
            cur_sec = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
            if cur_sec == want_sec {
                saw_section = true;
            }
            out.push(raw.to_owned());
            continue;
        }
        if !replaced && cur_sec == want_sec && !trimmed.starts_with('#') && !trimmed.starts_with(';') {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().to_ascii_lowercase() == want_key {
                    out.push(format!("{target_key}={new_value}"));
                    replaced = true;
                    continue;
                }
            }
        }
        out.push(raw.to_owned());
    }

    if !replaced {
        let entry = format!("{target_key}={new_value}");
        if let Some(pos) = insert_at {
            out.insert(pos, entry);
        } else if saw_section {
            out.push(entry);
        } else {
            if !out.is_empty() && !out.last().is_some_and(|l| l.is_empty()) {
                out.push(String::new());
            }
            out.push(format!("[{target_section}]"));
            out.push(entry);
        }
    }

    let mut joined = out.join(eol);
    if !joined.ends_with(eol) {
        joined.push_str(eol);
    }
    joined
}

fn spec_to_item(spec: &SettingSpec, values: &HashMap<(String, String), String>) -> SettingItem {
    let val = values
        .get(&(spec.section.to_ascii_lowercase(), spec.key.to_ascii_lowercase()))
        .cloned()
        .unwrap_or_else(|| spec.default.to_owned());
    let kind = match spec.kind {
        SpecKind::Toggle => SettingKind::Toggle { on: "1".into(), off: "0".into() },
        SpecKind::Number { min, max, step } => {
            SettingKind::Number { min: Some(min), max: Some(max), step: Some(step) }
        }
    };
    SettingItem {
        file: spec.file.to_owned(),
        group: spec.group.to_owned(),
        section: spec.section.to_owned(),
        key: spec.key.to_owned(),
        label: spec.label.to_owned(),
        detail: spec.detail.to_owned(),
        value: val,
        default: spec.default.to_owned(),
        kind,
    }
}

fn view_in_plugins(plugins: &Path) -> View {
    let Some((folder, installed)) = find_install_in(plugins) else {
        return View {
            installed: false,
            folder: None,
            builder_available: false,
            manifest: None,
            settings: Vec::new(),
        };
    };

    let ini_path = folder.join(INI_NAME);
    let ini_values = fs::read_to_string(&ini_path).map(|t| parse_ini(&t)).unwrap_or_default();
    let mut settings: Vec<SettingItem> = BRIDGE_SPECS.iter().map(|s| spec_to_item(s, &ini_values)).collect();

    if let Some(map_ini) = find_map_ini(plugins, &folder) {
        let map_values = fs::read_to_string(&map_ini).map(|t| parse_ini(&t)).unwrap_or_default();
        settings.extend(MAP_SPECS.iter().map(|s| spec_to_item(s, &map_values)));
    }

    let manifest = fs::read_to_string(folder.join(MANIFEST_NAME))
        .ok()
        .and_then(|raw| serde_json::from_str::<ManifestSummary>(&raw).ok());

    View {
        installed,
        folder: Some(folder.to_string_lossy().into_owned()),
        builder_available: find_builder(&folder).is_some(),
        manifest,
        settings,
    }
}

/// Returns the current OceanBridge installation status and editable settings.
pub fn view(config: &Config) -> Result<View> {
    let Ok(plugins) = store::plugins_dir(config) else {
        return Ok(View {
            installed: false,
            folder: None,
            builder_available: false,
            manifest: None,
            settings: Vec::new(),
        });
    };
    Ok(view_in_plugins(&plugins))
}

fn set_in_plugins(plugins: &Path, file: &str, section: &str, key: &str, value: &str) -> Result<()> {
    ensure!(!value.contains('\n') && !value.contains('\r'), "Setting value cannot span multiple lines.");
    let (folder, _) = find_install_in(plugins).context("OceanBridge is not installed yet.")?;
    let spec = BRIDGE_SPECS
        .iter()
        .chain(MAP_SPECS.iter())
        .find(|s| s.file == file && s.section == section && s.key == key)
        .context("Unknown OceanBridge setting.")?;

    match spec.kind {
        SpecKind::Toggle => ensure!(value == "0" || value == "1", "Toggle setting must be 0 or 1."),
        SpecKind::Number { min, max, .. } => {
            let parsed: f64 = value.trim().parse().context("Setting must be a number.")?;
            ensure!(parsed.is_finite() && parsed >= min && parsed <= max, "Value must be between {min} and {max}.");
        }
    }

    let target = match file {
        INI_NAME => {
            fs::create_dir_all(&folder).context("Creating OceanBridge settings folder")?;
            folder.join(INI_NAME)
        }
        MAP_INI_NAME => find_map_ini(plugins, &folder).unwrap_or_else(|| folder.join(MAP_INI_NAME)),
        _ => bail!("Unsupported OceanBridge settings file."),
    };

    let existing = fs::read_to_string(&target).unwrap_or_default();
    let updated = update_ini_text(&existing, section, key, value.trim());
    atomic_write(&target, updated.as_bytes()).with_context(|| format!("Saving {}", target.display()))
}

/// Saves one OceanBridge setting to its INI file.
pub fn set(config: &Config, file: &str, section: &str, key: &str, value: &str) -> Result<()> {
    let plugins = store::plugins_dir(config)?;
    set_in_plugins(&plugins, file, section, key, value)
}

/// Returns the OceanBridge folder so the launcher can open it in Explorer.
pub fn folder(config: &Config) -> Result<PathBuf> {
    let plugins = store::plugins_dir(config)?;
    let (dir, _) = find_install_in(&plugins).context("OceanBridge is not installed yet.")?;
    fs::create_dir_all(&dir).context("Creating OceanBridge folder")?;
    Ok(dir)
}

/// Launches the standalone OceanBridge builder window if present.
pub fn launch_builder(config: &Config) -> Result<()> {
    let plugins = store::plugins_dir(config)?;
    let (dir, _) = find_install_in(&plugins).context("OceanBridge is not installed yet.")?;
    let builder = find_builder(&dir)
        .context("The standalone OceanBridge builder was not found in the OceanBridge folder.")?;

    if builder.extension().is_some_and(|e| e.eq_ignore_ascii_case("py")) {
        let mut cmd = crate::process::command(Path::new("pythonw.exe"));
        cmd.arg(&builder).current_dir(&dir);
        if cmd.spawn().is_err() {
            crate::process::command(Path::new("python.exe"))
                .arg(&builder)
                .current_dir(&dir)
                .spawn()
                .context("Starting the standalone OceanBridge builder")?;
        }
    } else {
        crate::process::command(&builder)
            .current_dir(&dir)
            .spawn()
            .context("Starting the standalone OceanBridge builder")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstalled_plugins_dir_reports_not_installed() {
        let temp = tempfile::tempdir().unwrap();
        let v = view_in_plugins(temp.path());
        assert!(!v.installed);
        assert!(v.folder.is_none());
        assert!(v.settings.is_empty());
    }

    #[test]
    fn reads_and_updates_ocean_bridge_ini_preserving_comments_and_other_keys() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("ocean-bridge");
        fs::create_dir_all(&folder).unwrap();
        let ini = folder.join(INI_NAME);
        fs::write(
            &ini,
            "# keep me\n[boundary]\nexpand_min_x=-16000.0\n\n[bridge]\nclearance_z=78.0\nguard_oob_vehicles=1\n",
        )
        .unwrap();

        let v = view_in_plugins(temp.path());
        assert!(v.installed);
        let clearance = v.settings.iter().find(|s| s.key == "clearance_z").unwrap();
        assert_eq!(clearance.value, "78.0");

        set_in_plugins(temp.path(), INI_NAME, "bridge", "clearance_z", "92.0").unwrap();
        set_in_plugins(temp.path(), INI_NAME, "bridge", "god_mode_testing", "1").unwrap();

        let saved = fs::read_to_string(&ini).unwrap();
        assert!(saved.contains("# keep me"));
        assert!(saved.contains("expand_min_x=-16000.0"));
        assert!(saved.contains("clearance_z=92.0"));
        assert!(saved.contains("god_mode_testing=1"));
        assert!(saved.contains("guard_oob_vehicles=1"));
    }

    #[test]
    fn rejects_out_of_range_values() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("ocean-bridge");
        fs::create_dir_all(&folder).unwrap();
        assert!(set_in_plugins(temp.path(), INI_NAME, "bridge", "clearance_z", "9999").is_err());
        assert!(set_in_plugins(temp.path(), INI_NAME, "bridge", "guard_oob_vehicles", "maybe").is_err());
    }

    #[test]
    fn reads_manifest_and_builder_presence() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("ocean-bridge");
        fs::create_dir_all(folder.join("builder")).unwrap();
        fs::write(folder.join("builder").join("oceanbridge_builder.py"), "# builder").unwrap();
        fs::write(
            folder.join(MANIFEST_NAME),
            r#"{"status":"ready","version":"1.0","built_at":"2026-12-29"}"#,
        )
        .unwrap();

        let v = view_in_plugins(temp.path());
        assert!(v.installed);
        assert!(v.builder_available);
        let manifest = v.manifest.unwrap();
        assert_eq!(manifest.status, "ready");
        assert_eq!(manifest.version, "1.0");
    }
}
