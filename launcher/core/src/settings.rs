use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

pub type Values = BTreeMap<String, String>;
pub const DEFAULT: &str = "default";

/// One option of the title.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Def {
    pub key: String,
    label: String,
    about: String,
    default: Option<String>,
    advanced: bool,
    at_launch: bool,
    pub env: Option<String>,
    /// Text and number.
    pub choices: Vec<(String, f64)>,
}

/// The title's options. Written by VIbe-2.0's own test
/// `the_launchers_list_has_what_does_something`: only options that work there.
pub fn of() -> &'static [Def] {
    static NATIVE: OnceLock<Vec<Def>> = OnceLock::new();
    static NATIVE_2: OnceLock<Vec<Def>> = OnceLock::new();
    static TRANSLATION: OnceLock<Vec<Def>> = OnceLock::new();
    let (all, text) = match crate::bases::method() {
        crate::bases::Method::Native => (&NATIVE, include_str!("bases/vibe-2.0-settings.json")),
        crate::bases::Method::Native2 => (&NATIVE_2, include_str!("bases/native-2.0-settings.json")),
        crate::bases::Method::Translation => (&TRANSLATION, include_str!("bases/translation-settings.json")),
    };
    all.get_or_init(|| serde_json::from_str(text).expect("the list of the title's settings"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    choices: Vec<&'static str>,
    default_detail: Option<&'static str>,
    advanced: bool,
    launch_only: bool,
}

pub fn definitions() -> Vec<Definition> {
    of()
        .iter()
        .map(|def| Definition {
            key: &def.key,
            label: &def.label,
            description: &def.about,
            choices: def.choices.iter().map(|(text, _)| text.as_str()).collect(),
            default_detail: def.default.as_deref(),
            advanced: def.advanced,
            launch_only: def.at_launch,
        })
        .collect()
}

/// The size "Auto" stands for on a screen: the screen's own, or if that is not
/// offered the largest within it, of its shape where there is one.
pub fn size_for(screen: (u32, u32)) -> Option<&'static str> {
    let sizes = of().iter().find(|def| def.key == "resolution")?.choices.iter().filter_map(|(text, _)| {
        let (w, h) = text.split_once('x')?;
        Some((text.as_str(), w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
    });
    let shape = f64::from(screen.0) / f64::from(screen.1);
    sizes
        .filter(|&(_, w, h)| w <= screen.0 && h <= screen.1)
        .max_by_key(|&(_, w, h)| ((f64::from(w) / f64::from(h) / shape - 1.0).abs() < 0.03, u64::from(w) * u64::from(h)))
        .map(|(text, ..)| text)
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.split([';', '#']).next()?.trim()))
}

fn parse_value(def: &'static Def, value: &str) -> Option<&'static str> {
    if value.eq_ignore_ascii_case(DEFAULT) {
        return Some(DEFAULT);
    }
    def.choices
        .iter()
        .find(|(text, _)| text.eq_ignore_ascii_case(value))
        .or_else(|| {
            let number = value.parse::<f64>().ok()?;
            def.choices
                .iter()
                .find(|(_, choice)| (choice - number).abs() < 1e-4)
        })
        .map(|(text, _)| text.as_str())
}

fn parse(text: &str) -> Values {
    let mut values = Values::new();
    for (key, value) in text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(entry)
    {
        if let Some(def) = of().iter().find(|def| !def.at_launch && def.key == key)
            && let Some(value) = parse_value(def, value)
        {
            if value == DEFAULT {
                values.remove(key);
            } else {
                values.insert(key.into(), value.into());
            }
        }
    }
    values
}

pub fn read_optional(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("Reading {}", path.display())),
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .context("Destination has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist(path)
        .with_context(|| format!("Replacing {}", path.display()))?;
    Ok(())
}

/// Where the title keeps its saves and settings within a profile's data
/// folder. In the folder itself are those of VIbe 1.0, which are only read.
pub fn base_data_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("bases").join(crate::bases::method().id())
}

pub fn path(data_dir: &Path) -> PathBuf {
    base_data_dir(data_dir).join(crate::title::id()).join("settings.ini")
}

/// The settings file's text. Until a profile has one, it begins with what is
/// known here of its settings from VIbe 1.0.
fn read(data_dir: &Path) -> Result<String> {
    let path = path(data_dir);
    if path.exists() {
        return read_optional(&path);
    }
    // Native 2.0 begins with what the player has for Native.
    if crate::bases::method() == crate::bases::Method::Native2 {
        let native = data_dir.join("bases").join(crate::bases::BASE_ID).join(crate::title::id()).join("settings.ini");
        if native.exists() {
            return rewrite("", &parse(&read_optional(&native)?));
        }
    }
    let earlier = read_optional(&data_dir.join(crate::title::id()).join("settings.ini"))?;
    rewrite("", &parse(&earlier))
}

pub fn load(data_dir: &Path) -> Result<Values> {
    Ok(parse(&read(data_dir)?))
}

fn comment_only(line: &str) -> Option<String> {
    let (_, value) = line.split_once('=')?;
    let i = value.find([';', '#'])?;
    let leading = &line[..line.len() - line.trim_start().len()];
    Some(format!("{leading}{}", &value[i..]))
}

fn rewrite(text: &str, changes: &Values) -> Result<String> {
    let defs: HashMap<_, _> = of().iter().map(|def| (def.key.as_str(), def)).collect();
    for (key, value) in changes {
        let def = defs
            .get(key.as_str())
            .with_context(|| format!("Unknown setting {key}"))?;
        ensure!(!def.at_launch, "{key} is a launch setting");
        ensure!(
            value == DEFAULT || def.choices.iter().any(|(text, _)| text == value),
            "Invalid value for {}",
            def.label
        );
    }

    let (bom, source) = text
        .strip_prefix('\u{feff}')
        .map_or(("", text), |source| ("\u{feff}", source));
    let newline = if source.contains("\r\n") || source.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<_> = source.lines().collect();
    let last: HashMap<_, _> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| entry(line).map(|(key, _)| (key, i)))
        .collect();
    let mut explicit_defaults = HashSet::new();
    for (key, value) in lines.iter().filter_map(|line| entry(line)) {
        if let Some(def) = defs.get(key)
            && let Some(value) = parse_value(def, value)
        {
            if value == DEFAULT {
                explicit_defaults.insert(key);
            } else {
                explicit_defaults.remove(key);
            }
        }
    }
    let mut written = HashSet::new();
    let mut out = Vec::with_capacity(lines.len() + changes.len());
    for (i, line) in lines.into_iter().enumerate() {
        let Some((key, value)) = entry(line) else {
            out.push(line.to_owned());
            continue;
        };
        let Some(def) = defs.get(key) else {
            out.push(line.to_owned());
            continue;
        };

        if let Some(new) = changes.get(key) {
            if new != DEFAULT && last.get(key) == Some(&i) {
                let (prefix, value) = line.split_once('=').unwrap();
                let after_indent = value.trim_start();
                let whitespace = &value[..value.len() - after_indent.len()];
                let suffix = after_indent.find([';', '#']).map_or("", |pos| {
                    let start = after_indent[..pos].trim_end().len();
                    &after_indent[start..]
                });
                let suffix = if suffix.starts_with([';', '#']) {
                    format!(" {suffix}")
                } else {
                    suffix.to_owned()
                };
                out.push(format!("{prefix}={whitespace}{new}{suffix}"));
                written.insert(key);
            } else if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else if def.at_launch
            || explicit_defaults.contains(key)
            || value.eq_ignore_ascii_case(DEFAULT)
        {
            if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else {
            out.push(line.to_owned());
        }
    }

    for (advanced, section) in [(false, "picture"), (true, "untested")] {
        let additions: Vec<_> = of()
            .iter()
            .filter_map(|def| {
                let value = changes.get(&def.key)?;
                (def.advanced == advanced && value != DEFAULT && !written.contains(def.key.as_str()))
                    .then(|| format!("{} = {value}", def.key))
            })
            .collect();
        if additions.is_empty() {
            continue;
        }
        let header = format!("[{section}]");
        if let Some(start) = out
            .iter()
            .rposition(|line| line.trim().eq_ignore_ascii_case(&header))
        {
            let end = out[start + 1..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map_or(out.len(), |next| start + 1 + next);
            let after = (start + 1..end)
                .rev()
                .find(|i| entry(&out[*i]).is_some())
                .unwrap_or(start);
            out.splice(after + 1..after + 1, additions);
        } else {
            if out.last().is_some_and(|line| !line.is_empty()) {
                out.push(String::new());
            }
            out.push(header);
            out.extend(additions);
        }
    }

    if out.is_empty() {
        return Ok(bom.to_owned());
    }
    Ok(format!("{bom}{}{newline}", out.join(newline)))
}

pub fn save(data_dir: &Path, changes: &Values) -> Result<Values> {
    let path = path(data_dir);
    let before = read(data_dir)?;
    let after = rewrite(&before, changes)?;
    if before != after || !path.exists() {
        atomic_write(&path, after.as_bytes())?;
    }
    Ok(parse(&after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_person_fov_has_a_distinct_default_and_preserves_camera_mode() {
        let key = "first_person_fov";
        let def = definitions().into_iter().find(|d| d.key == key).unwrap();
        assert_eq!(def.choices, (70..=120).map(|v| v.to_string()).collect::<Vec<_>>());
        let change = |value: &str| Values::from([(key.into(), value.into())]);
        let text = "[picture]\nfirst_person = off\n";
        for value in ["70", "91", "120"] {
            let saved = rewrite(text, &change(value)).unwrap();
            assert_eq!(parse(&saved)[key], value);
            assert_eq!(parse(&saved)["first_person"], "off");
            assert!(!parse(&rewrite(&saved, &change("default")).unwrap()).contains_key(key));
        }
        for invalid in ["69", "121", "90.5", "NaN"] {
            assert!(rewrite(text, &change(invalid)).is_err());
        }
    }

    #[test]
    fn auto_is_the_screens_own_size() {
        let mut config = crate::config::Config::default();
        config.launch.translation_base = crate::bases::TRANSLATION_ID.into();
        crate::bases::choose(&config);
        for (screen, size) in [
            ((2560, 1440), "2560x1440"),
            ((3840, 2160), "3840x2160"),
            ((3440, 1440), "3440x1440"),
            ((1920, 1200), "1920x1200"),
            // Not offered: the largest of its shape, else the largest within it.
            ((5120, 1440), "3840x1080"),
            ((2736, 1539), "2560x1440"),
        ] {
            assert_eq!(size_for(screen), Some(size), "{screen:?}");
        }
        assert_eq!(size_for((320, 200)), None);
    }

    #[test]
    fn picture_settings_round_trip_by_text_and_number() {
        let (reflex, scale) = ("reflex", "upscaler_mode");
        let def = definitions().into_iter().find(|d| d.key == "ray_reconstruction").unwrap();
        assert_eq!(def.default_detail, Some("off"));
        assert_eq!(def.choices, ["off", "on"]);
        assert_eq!(parse("upscaler_mode = 0.58")[scale], "balanced");
        let changes = Values::from([(reflex.into(), "boost".into()), (scale.into(), "balanced".into())]);
        let text = rewrite("", &changes).unwrap();
        assert!(text.starts_with("[picture]"));
        assert_eq!(parse(&text), changes);
        let text = text.replace("reflex = boost", "reflex = boost ; local experiment");
        let reset = Values::from([(reflex.into(), "off".into()), (scale.into(), DEFAULT.into())]);
        let saved = rewrite(&text, &reset).unwrap();
        assert!(saved.contains("reflex = off ; local experiment"));
        assert_eq!(parse(&saved), Values::from([(reflex.into(), "off".into())]));
        for (key, invalid) in [(reflex, "warp"), (scale, "20%")] {
            assert!(rewrite("", &Values::from([(key.into(), invalid.into())])).is_err());
        }
    }

    #[test]
    fn upscaling_and_frame_generation_offer_every_maker() {
        let find = |key: &str| definitions().into_iter().find(|d| d.key == key).unwrap();
        assert_eq!(find("upscaler").choices, ["off", "dlss", "fsr", "xess"]);
        assert_eq!(find("frame_generation").choices, ["off", "2x", "3x", "4x"]);
        let generator = find("frame_generator");
        assert_eq!(generator.choices, ["auto", "dlss", "fsr", "xess"]);
        assert_eq!(generator.default_detail, Some("auto"));
        let all = Values::from([("upscaler".into(), "xess".into()), ("frame_generator".into(), "fsr".into())]);
        assert_eq!(parse(&rewrite("", &all).unwrap()), all);
    }

    #[test]
    fn upscaler_mode_native_loads_by_text_and_number() {
        for line in ["upscaler_mode = native\r\n", "upscaler_mode = 1.0\r\n"] {
            let temp = tempfile::tempdir().unwrap();
            let text = format!("[picture]\r\n{line}");
            atomic_write(&path(temp.path()), text.as_bytes()).unwrap();
            assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "native", "{line}");
        }
    }

    #[test]
    fn round_trip_preserves_comments_sections_and_f10_edits() {
        let temp = tempfile::tempdir().unwrap();
        let original = concat!(
            "\u{feff}; header\r\n[picture]\r\n",
            "frame_rate = 40 ; cap\r\n",
            "frame_rate = 60 # active\r\n",
            "resolution = 1280x720 ; launch only\r\n",
            "taa = default ; existing note\r\n",
            "upscaler_mode = 0.5\r\n",
            "newer_key = setting\r\n",
            "[untested]\r\n",
            "water_quality = high\r\n",
        );
        atomic_write(&path(temp.path()), original.as_bytes()).unwrap();
        assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "performance");
        let edits = Values::from([
            ("frame_rate".into(), "30".into()),
            ("motion_blur".into(), "off".into()),
            ("vehicle_hd_count".into(), "4".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        let updated = fs::read_to_string(path(temp.path())).unwrap();
        assert!(updated.starts_with("\u{feff}; header\r\n[picture]"));
        for comment in ["; cap", "# active", "; launch only", "; existing note"] {
            assert!(updated.contains(comment));
        }
        assert!(updated.contains("newer_key = setting"));
        assert_eq!(loaded["water_quality"], "high");
        assert_eq!(loaded["frame_rate"], "30");
        assert_eq!(loaded, load(temp.path()).unwrap());
        assert!(!updated.contains("resolution ="));
        assert!(!updated.contains(" = default"));
        assert_eq!(rewrite(&updated, &edits).unwrap(), updated);
    }

    #[test]
    fn removing_a_default_override_does_not_reactivate_a_duplicate() {
        let text = "taa = 1\ntaa = default\n";
        let cleaned = rewrite(text, &Values::new()).unwrap();
        assert!(parse(&cleaned).is_empty());
    }

    #[test]
    fn screen_effect_toggles_round_trip_through_settings_ini() {
        let temp = tempfile::tempdir().unwrap();
        let edits = Values::from([
            ("depth_of_field".into(), "off".into()),
            ("vignette".into(), "off".into()),
            ("aim_vignette".into(), "off".into()),
            ("dark_edges".into(), "off".into()),
            ("heat_haze".into(), "off".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            assert_eq!(loaded.get(key).map(String::as_str), Some("off"), "{key}");
        }
        assert!(rewrite("", &Values::from([("resolution".into(), "1920x1080".into())])).is_err());
    }

    #[test]
    fn a_key_stands_in_the_list_once() {
        let keys: HashSet<_> = of().iter().map(|def| def.key.as_str()).collect();
        assert_eq!(keys.len(), of().len());
        // Options of VIbe 1.0 that do nothing here are not offered.
        for key in ["rr_raw", "hdr", "neural_rendering", "texture_sharpness", "frame_warp"] {
            assert!(!keys.contains(key), "{key}");
        }
        for key in ["output_size", "live_vsync", "sun_shadow_sharpness", "panel_side"] {
            assert!(keys.contains(key), "{key}");
        }
    }

    #[test]
    fn a_profile_begins_with_what_is_known_of_its_1_0_settings() {
        let temp = tempfile::tempdir().unwrap();
        let one = |key: &str, value: &str| Values::from([(key.into(), value.into())]);
        assert!(load(temp.path()).unwrap().is_empty());
        let theirs = temp.path().join(crate::title::id()).join("settings.ini");
        let text = "[picture]\r\nupscaler = fsr ; mine\r\nhdr = on\r\n";
        atomic_write(&theirs, text.as_bytes()).unwrap();
        assert_eq!(load(temp.path()).unwrap(), one("upscaler", "fsr"));
        assert!(!path(temp.path()).exists(), "reading writes nothing");
        // Saving keeps them, in a file of this version's own.
        let saved = save(temp.path(), &one("live_vsync", "half")).unwrap();
        assert_eq!((saved["upscaler"].as_str(), saved["live_vsync"].as_str(), saved.len()), ("fsr", "half", 2));
        assert_eq!(fs::read_to_string(&theirs).unwrap(), text);
        // From then on the two are separate.
        save(temp.path(), &one("upscaler", DEFAULT)).unwrap();
        atomic_write(&theirs, b"[picture]\r\nupscaler = xess\r\n").unwrap();
        assert_eq!(load(temp.path()).unwrap(), one("live_vsync", "half"));
        assert!(save(temp.path(), &one("hdr", "on")).is_err());
        assert_ne!(path(temp.path()), theirs);
    }

    #[test]
    fn lines_it_does_not_know_stay_as_they_are() {
        let text = "[picture]\nneural_rendering = on ; mine\nhdr = on\n";
        let saved = rewrite(text, &Values::from([("reflex".into(), "boost".into())])).unwrap();
        assert!(saved.contains("neural_rendering = on ; mine\nhdr = on\nreflex = boost"));
        assert_eq!(parse(&saved), Values::from([("reflex".into(), "boost".into())]));
    }
}
