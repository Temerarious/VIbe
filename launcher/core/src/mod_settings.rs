//! Tools > Mod Settings: the settings of the installed mods, whatever mods they are.
//!
//! A mod keeps its settings in an .ini of its own. It can say what they are
//! with a file in the folder `mod-settings` beside `plugins`:
//!
//! ```json
//! { "name": "My mod", "file": "plugins/my-mod.ini", "settings": [
//!   { "section": "sound", "key": "volume", "label": "Volume", "detail": "How loud it is.",
//!     "type": "number", "min": 0, "max": 100, "step": 5, "default": "80" },
//!   { "key": "mode", "type": "choice", "options": [ { "value": "a", "label": "Quiet" }, { "value": "b" } ] } ] }
//! ```
//!
//! `type` is `toggle`, `number`, `choice` or `text`. Every other .ini in
//! `plugins` and `scripts` (or a folder in them) gets its page out of what is
//! in it: the comment above a setting is what the page says of it.
//!
//! A change replaces that one value in the file as it is at that moment.
//! Comments, order and everything else stay.
use crate::{config::Config, mods, settings::atomic_write, store};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, ops::Range, path::{Path, PathBuf}, sync::Mutex};

/// The folder of the mods' own descriptions, beside `plugins`.
pub const FOLDER: &str = "mod-settings";
const MAX_FILE: u64 = 1024 * 1024;
const MAX_MODS: usize = 100;
const MAX_SETTINGS: usize = 1000;
const MAX_VALUE: usize = 1000;
const MAX_DETAIL: usize = 1200;
/// What a mod writes for itself, not for the player.
const NOT_SETTINGS: &[&str] = &["state.ini", "desktop.ini"];

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Kind {
    Toggle { on: String, off: String },
    Number { min: Option<f64>, max: Option<f64>, step: Option<f64> },
    Choice { options: Vec<Choice> },
    Text,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub section: String,
    pub key: String,
    pub label: String,
    pub detail: String,
    pub value: String,
    pub default: Option<String>,
    pub kind: Kind,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSettings {
    /// Its settings file, from VIbe's folder on.
    pub id: String,
    pub name: String,
    pub settings: Vec<Setting>,
    /// Why there are none, where the file cannot be read.
    pub problem: Option<String>,
}

#[derive(Deserialize)]
struct Described {
    name: String,
    file: String,
    #[serde(default)]
    settings: Vec<DescribedSetting>,
}

#[derive(Deserialize)]
struct DescribedSetting {
    #[serde(default)]
    section: String,
    key: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    detail: String,
    #[serde(default, rename = "type")]
    kind: String,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    #[serde(default)]
    options: Vec<Choice>,
    default: Option<String>,
}

// ---------------------------------------------------------------------------
// The .ini itself

struct Entry {
    section: String,
    key: String,
    value: String,
    /// Where the value is in the text (inside its quotes, if it has any).
    at: Range<usize>,
    comment: String,
}

/// The value without the comment behind it, as a range of `text`.
fn value_range(text: &str, start: usize, end: usize) -> Range<usize> {
    let raw = &text[start..end];
    let mut stop = raw.len();
    let bytes = raw.as_bytes();
    for (i, c) in raw.char_indices() {
        let before = i == 0 || bytes[i - 1].is_ascii_whitespace();
        let after = bytes.get(i + 1).is_none_or(|b| b.is_ascii_whitespace());
        if matches!(c, ';' | '#') && before && after {
            stop = i;
            break;
        }
    }
    let part = &raw[..stop];
    let from = start + part.len() - part.trim_start().len();
    let to = from + part.trim().len();
    let value = &text[from..to];
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') { from + 1..to - 1 } else { from..to }
}

fn entries(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let (mut section, mut comment, mut at) = (String::new(), String::new(), 0);
    for whole in text.split_inclusive('\n') {
        let start = at;
        at += whole.len();
        let line = whole.trim_end_matches(['\n', '\r']);
        let plain = line.trim_start_matches('\u{feff}').trim();
        if plain.is_empty() {
            comment.clear();
        } else if plain.starts_with([';', '#']) || plain.starts_with("//") {
            let words = plain.trim_start_matches([';', '#', '/']).trim();
            if !comment.is_empty() {
                comment.push(' ');
            }
            comment.push_str(words);
        } else if let Some(name) = plain.strip_prefix('[').and_then(|s| s.split_once(']')) {
            section = name.0.trim().to_owned();
            comment.clear();
        } else if let Some(equals) = line.find('=') {
            let key = line[..equals].trim_start_matches('\u{feff}').trim();
            let range = value_range(text, start + equals + 1, start + line.len());
            if !key.is_empty() {
                out.push(Entry {
                    section: section.clone(),
                    key: key.to_owned(),
                    value: text[range.clone()].to_owned(),
                    at: range,
                    comment: std::mem::take(&mut comment),
                });
            }
        }
    }
    out
}

fn same(entry: &Entry, section: &str, key: &str) -> bool {
    entry.section.eq_ignore_ascii_case(section) && entry.key.eq_ignore_ascii_case(key)
}

/// The text with one value changed, or with the setting added to its section.
fn with_value(text: &str, section: &str, key: &str, value: &str) -> Result<String> {
    let before = entries(text);
    let mut hits = before.iter().filter(|e| same(e, section, key));
    let hit = hits.next();
    ensure!(hits.next().is_none(), "{key} is in this file more than once. Change it in the file itself.");
    let mut out = text.to_owned();
    if let Some(entry) = hit {
        out.replace_range(entry.at.clone(), value);
    } else {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let line = format!("{key}={value}{eol}");
        let last = before.iter().rfind(|e| e.section.eq_ignore_ascii_case(section)).map(|e| e.at.end);
        if let Some(end) = last {
            let next = out[end..].find('\n').map(|n| end + n + 1);
            match next {
                Some(next) => out.insert_str(next, &line),
                None => out.push_str(&format!("{eol}{line}")),
            }
        } else if section.is_empty() {
            // Before the first section; a byte order mark stays the first thing.
            let first = if out.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
            out.insert_str(first, &line);
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str(eol);
            }
            out.push_str(&format!("[{section}]{eol}{line}"));
        }
    }
    // Read it back: nothing else may have changed.
    let after = entries(&out);
    let added = usize::from(hit.is_none());
    let others = |list: &[Entry]| {
        list.iter().filter(|e| !same(e, section, key)).map(|e| (e.section.clone(), e.key.clone(), e.value.clone())).collect::<Vec<_>>()
    };
    ensure!(
        after.len() == before.len() + added
            && others(&after) == others(&before)
            && after.iter().any(|e| same(e, section, key) && e.value == value),
        "This value cannot be written into the mod's settings file."
    );
    Ok(out)
}

// ---------------------------------------------------------------------------
// What a setting is, where the mod does not say

const SWITCHES: &[(&str, &str)] = &[("1", "0"), ("true", "false"), ("yes", "no"), ("on", "off")];
/// Endings of names that hold an amount, also when it is 0 or 1 at the moment.
const AMOUNTS: &[&str] = &[
    "ms", "s", "sec", "secs", "seconds", "minutes", "m", "px", "min", "max", "count", "index", "scale", "size", "height", "width",
    "speed", "volume", "strength", "level", "distance", "radius", "x", "y", "z", "number", "limit", "mode", "delay", "after",
];

fn switch_of(value: &str) -> Option<Kind> {
    let (on, off) = SWITCHES.iter().find(|(on, off)| value.eq_ignore_ascii_case(on) || value.eq_ignore_ascii_case(off))?;
    let first = value.chars().next()?;
    // In the letters the file has: True, TRUE or true.
    let like = |word: &str| {
        if value.len() > 1 && value.chars().all(|c| c.is_ascii_uppercase()) {
            word.to_ascii_uppercase()
        } else if first.is_ascii_uppercase() {
            word[..1].to_ascii_uppercase() + &word[1..]
        } else {
            word.to_owned()
        }
    };
    Some(Kind::Toggle { on: like(on), off: like(off) })
}

/// `(0-100)` in a comment.
fn range_in(comment: &str) -> Option<(f64, f64)> {
    comment.split('(').skip(1).find_map(|rest| {
        let inside = rest.split_once(')')?.0;
        let (low, high) = inside.split_once(['-', '–']).or_else(|| inside.split_once(".."))?;
        let (low, high) = (low.trim().parse::<f64>().ok()?, high.trim().parse::<f64>().ok()?);
        (low.is_finite() && high.is_finite() && low < high).then_some((low, high))
    })
}

/// Whether a comment explains one of these values ("2 = ..." or "2: ...").
fn explains(comment: &str, values: std::ops::RangeInclusive<char>) -> bool {
    let words: Vec<char> = comment.chars().collect();
    words.iter().enumerate().any(|(i, c)| {
        values.contains(c)
            && (i == 0 || !words[i - 1].is_ascii_alphanumeric() && words[i - 1] != '.')
            && words[i + 1..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| matches!(c, '=' | ':'))
    })
}

fn guess(entry: &Entry) -> Kind {
    let value = entry.value.as_str();
    let number = value.parse::<f64>().ok().filter(|n| n.is_finite() && !value.contains(['e', 'E', 'n', 'N']));
    if let (Some(n), Some((min, max))) = (number, range_in(&entry.comment))
        && (min..=max).contains(&n)
        && (min, max) != (0.0, 1.0)
    {
        return Kind::Number { min: Some(min), max: Some(max), step: None };
    }
    let name = entry.key.to_ascii_lowercase();
    let amount = AMOUNTS.contains(&name.rsplit(['_', '-', '.', ' ']).next().unwrap_or_default());
    let third = explains(&entry.comment, '2'..='9');
    if number.is_none() || !third && (!amount || explains(&entry.comment, '1'..='1')) {
        if let Some(kind) = switch_of(value) {
            return kind;
        }
    }
    if number.is_some() { Kind::Number { min: None, max: None, step: None } } else { Kind::Text }
}

/// `conn_lost_after` as "Conn lost after".
fn words_of(name: &str) -> String {
    let words = name.replace(['_', '-'], " ");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = words.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn short(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most { text } else { text.chars().take(most).chain(['…']).collect() }
}

fn found_settings(text: &str) -> Vec<Setting> {
    let all = entries(text);
    let mut times: HashMap<(String, String), usize> = HashMap::new();
    let id = |e: &Entry| (e.section.to_lowercase(), e.key.to_lowercase());
    for e in &all {
        *times.entry(id(e)).or_default() += 1;
    }
    all.iter()
        // A key that is there more than once is a list of the mod's own.
        .filter(|e| times[&id(e)] == 1)
        .take(MAX_SETTINGS)
        .map(|e| Setting {
            section: e.section.clone(),
            key: e.key.clone(),
            label: words_of(&e.key),
            detail: short(&e.comment, MAX_DETAIL),
            value: e.value.clone(),
            default: None,
            kind: guess(e),
        })
        .collect()
}

fn described_settings(text: &str, wanted: Vec<DescribedSetting>) -> Vec<Setting> {
    let all = entries(text);
    let mut out: Vec<Setting> = Vec::new();
    for s in wanted.into_iter().take(MAX_SETTINGS) {
        let plain = |t: &str| !t.contains(['=', '[', ']', '\n', '\r']) && t.trim() == t && !t.chars().any(char::is_control);
        if s.key.is_empty() || s.key.starts_with([';', '#', '/']) || !plain(&s.key) || !plain(&s.section)
            || out.iter().any(|o| o.section.eq_ignore_ascii_case(&s.section) && o.key.eq_ignore_ascii_case(&s.key))
        {
            continue;
        }
        let there = all.iter().find(|e| same(e, &s.section, &s.key));
        let value = there.map(|e| e.value.clone()).or_else(|| s.default.clone()).unwrap_or_default();
        let kind = match s.kind.as_str() {
            "toggle" => switch_of(&value).or_else(|| switch_of(s.default.as_deref()?)).unwrap_or(Kind::Toggle { on: "1".into(), off: "0".into() }),
            "number" => Kind::Number { min: s.min, max: s.max, step: s.step.filter(|n| *n > 0.0) },
            "choice" if !s.options.is_empty() => Kind::Choice { options: s.options },
            "text" => Kind::Text,
            _ => there.map(guess).unwrap_or(Kind::Text),
        };
        out.push(Setting {
            label: if s.label.is_empty() { words_of(&s.key) } else { short(&s.label, 120) },
            section: s.section,
            key: s.key,
            detail: short(&s.detail, MAX_DETAIL),
            value,
            default: s.default,
            kind,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// The files

/// A mod's settings file: an .ini or .cfg inside `plugins`, `scripts` or
/// `mods`, with no links on the way.
fn file_of(runner: &Path, id: &str) -> Result<PathBuf> {
    let parts: Vec<&str> = id.split('/').collect();
    let first = parts[0].to_ascii_lowercase();
    let name = parts[parts.len() - 1].to_ascii_lowercase();
    ensure!(
        parts.len() >= 2
            && matches!(first.as_str(), "plugins" | "scripts" | "mods")
            && parts.iter().all(|p| mods::safe_name(p) && *p != "." && *p != "..")
            && (name.ends_with(".ini") || name.ends_with(".cfg")),
        "This is not a mod's settings file: {id}"
    );
    let path = parts.iter().fold(runner.to_owned(), |p, part| p.join(part));
    mods::check_dir(path.parent().context("no folder")?)?;
    Ok(path)
}

fn read(path: &Path) -> Result<String> {
    let bytes = mods::read_optional(path, MAX_FILE)?.unwrap_or_default();
    let text = String::from_utf8(bytes).ok().filter(|t| !t.contains('\0'));
    text.context("This file is not plain UTF-8 text, so it can only be changed in the file itself.")
}

fn names_in(dir: &Path, ending: &str) -> Result<Vec<String>> {
    if !mods::check_dir(dir)? {
        return Ok(Vec::new());
    }
    let mut out: Vec<String> = fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| if ending.is_empty() { t.is_dir() } else { t.is_file() }))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| mods::safe_name(n) && n.to_ascii_lowercase().ends_with(ending))
        .collect();
    out.sort_by_key(|n| n.to_lowercase());
    Ok(out)
}

fn described(runner: &Path) -> Result<Vec<(String, Result<Described>)>> {
    let dir = runner.join(FOLDER);
    let read_one = |name: &str| -> Result<Described> {
        let bytes = mods::read_optional(&dir.join(name), MAX_FILE)?.context("The file is gone.")?;
        let mut d: Described = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
        d.file = d.file.replace('\\', "/");
        file_of(runner, &d.file)?;
        Ok(d)
    };
    Ok(names_in(&dir, ".json")?.into_iter().take(MAX_MODS).map(|n| { let d = read_one(&n); (n, d) }).collect())
}

fn list(runner: &Path) -> Result<Vec<ModSettings>> {
    let mut out: Vec<ModSettings> = Vec::new();
    for (file, d) in described(runner)? {
        match d {
            Ok(d) => {
                if out.iter().any(|m| m.id.eq_ignore_ascii_case(&d.file)) {
                    continue;
                }
                let text = file_of(runner, &d.file).and_then(|p| read(&p));
                let (settings, problem) = match text {
                    Ok(text) if d.settings.is_empty() => (found_settings(&text), None),
                    Ok(text) => (described_settings(&text, d.settings), None),
                    Err(e) => (Vec::new(), Some(format!("{e:#}"))),
                };
                out.push(ModSettings { id: d.file, name: short(&d.name, 80), settings, problem });
            }
            Err(e) => out.push(ModSettings {
                id: format!("{FOLDER}/{file}"),
                name: words_of(file.trim_end_matches(".json")),
                settings: Vec::new(),
                problem: Some(format!("{e:#}")),
            }),
        }
    }
    let owners = store::owners(runner);
    for root in ["plugins", "scripts"] {
        let mut folders = vec![root.to_owned()];
        folders.extend(names_in(&runner.join(root), "")?.into_iter().filter(|n| !n.starts_with('.')).map(|n| format!("{root}/{n}")));
        for folder in folders {
            for name in names_in(&runner.join(&folder), ".ini")? {
                let id = format!("{folder}/{name}");
                if NOT_SETTINGS.contains(&name.to_ascii_lowercase().as_str()) || out.iter().any(|m| m.id.eq_ignore_ascii_case(&id)) {
                    continue;
                }
                let (settings, problem) = match read(&runner.join(&folder).join(&name)) {
                    Ok(text) => (found_settings(&text), None),
                    Err(e) => (Vec::new(), Some(format!("{e:#}"))),
                };
                if settings.is_empty() && problem.is_none() {
                    continue;
                }
                // The mod it came with, or the one whose plugin or folder has its name.
                let stem = &name[..name.len() - 4];
                let place = folder.strip_prefix(root).unwrap_or_default().trim_start_matches('/');
                let near = if place.is_empty() { stem } else { place };
                let own = [id.clone(), format!("plugins/{near}.asi"), format!("scripts/{near}.luau")]
                    .iter()
                    .find_map(|file| owners.get(&file.to_lowercase()).cloned());
                out.push(ModSettings { name: own.unwrap_or_else(|| words_of(stem)), id, settings, problem });
            }
        }
    }
    // A mod with several files: each says which one it is.
    let mut times: HashMap<String, usize> = HashMap::new();
    for m in &out {
        *times.entry(m.name.to_lowercase()).or_default() += 1;
    }
    for m in out.iter_mut().filter(|m| times[&m.name.to_lowercase()] > 1) {
        let file = m.id.rsplit('/').next().unwrap_or_default();
        m.name = format!("{} ({})", m.name, words_of(file.rsplit_once('.').map_or(file, |f| f.0)));
    }
    out.truncate(MAX_MODS);
    out.sort_by_key(|m| m.name.to_lowercase());
    Ok(out)
}

pub fn view(config: &Config) -> Result<Vec<ModSettings>> {
    list(&mods::runner(config)?)
}

fn check(setting: &Setting, value: &str) -> Result<()> {
    ensure!(
        value.len() <= MAX_VALUE && !value.chars().any(char::is_control) && value.trim() == value,
        "This value cannot be written into the mod's settings file."
    );
    match &setting.kind {
        Kind::Toggle { on, off } => ensure!(value == on || value == off, "Choose on or off."),
        Kind::Choice { options } => ensure!(options.iter().any(|o| o.value == value), "Choose one of the list."),
        Kind::Number { min, max, .. } => {
            let Some(n) = value.parse::<f64>().ok().filter(|n| n.is_finite()) else { bail!("Enter a number.") };
            ensure!(min.is_none_or(|m| n >= m) && max.is_none_or(|m| n <= m), "This number is outside of what the mod takes.");
        }
        Kind::Text => (),
    }
    Ok(())
}

fn change(runner: &Path, id: &str, section: &str, key: &str, value: &str) -> Result<()> {
    // One change at a time: each is made to the file as the one before left it.
    static BUSY: Mutex<()> = Mutex::new(());
    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let all = list(runner)?;
    let setting = all
        .iter()
        .find(|m| m.id == id)
        .and_then(|m| m.settings.iter().find(|s| s.section == section && s.key == key))
        .context("This setting is not there any more. Open the page again.")?;
    check(setting, value)?;
    let path = file_of(runner, id)?;
    let text = read(&path)?;
    let next = with_value(&text, section, key, value)?;
    if next != text {
        atomic_write(&path, next.as_bytes())?;
    }
    Ok(())
}

pub fn set(config: &Config, id: &str, section: &str, key: &str, value: &str) -> Result<()> {
    change(&mods::runner(config)?, id, section, key, value)
}

/// The folder of a mod's settings file; without a mod, the one for
/// descriptions, which is made if it is not there.
pub fn folder(config: &Config, id: Option<&str>) -> Result<PathBuf> {
    let runner = mods::runner(config)?;
    match id {
        Some(id) if !id.starts_with(FOLDER) => Ok(file_of(&runner, id)?.parent().context("no folder")?.to_owned()),
        _ => {
            let dir = runner.join(FOLDER);
            mods::create_dir(&dir)?;
            Ok(dir)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "; My mod\r\n; by me\r\n\r\n; How loud it is (0-100)\r\nvolume = 80 ; percent\r\n# 0: off, 1: on\r\nenabled=1\r\n; 0 = a, 1 = b, 2 = c\r\napply=1\r\nfade_ms=0\r\n; soft_delay=1: later, 0: at once\r\nsoft_delay=1\r\n\r\n[look]\r\nname=\"A name\"\r\ncolor=#ff0000\r\nitem=a\r\nitem=b\r\nShadow=True\r\nvolume=3.5\r\n";

    fn mods_dir() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_str().unwrap().trim_start_matches(r"\\?\"));
        fs::create_dir_all(root.join("plugins/other")).unwrap();
        fs::write(root.join("plugins/my_mod.ini"), INI).unwrap();
        fs::write(root.join("plugins/other/state.ini"), "at=1\n").unwrap();
        (dir, root)
    }

    #[test]
    fn a_page_is_made_out_of_an_ini_and_its_comments() {
        let (_dir, root) = mods_dir();
        let all = list(&root).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].name.as_str(), all[0].id.as_str()), ("My mod", "plugins/my_mod.ini"));
        let s = &all[0].settings;
        let of = |section: &str, key: &str| s.iter().find(|s| s.section == section && s.key == key).unwrap();
        assert_eq!(s.len(), 9, "the list of items is left out");
        assert_eq!(of("", "volume").kind, Kind::Number { min: Some(0.0), max: Some(100.0), step: None });
        assert_eq!((of("", "volume").value.as_str(), of("", "volume").detail.as_str()), ("80", "How loud it is (0-100)"));
        assert_eq!(of("", "enabled").kind, Kind::Toggle { on: "1".into(), off: "0".into() });
        assert!(matches!(of("", "apply").kind, Kind::Number { .. }), "it has a third value");
        assert!(matches!(of("", "fade_ms").kind, Kind::Number { .. }), "an amount");
        assert!(matches!(of("", "soft_delay").kind, Kind::Toggle { .. }), "its comment says what 1 is");
        assert_eq!((of("look", "name").value.as_str(), &of("look", "name").kind), ("A name", &Kind::Text));
        assert_eq!(of("look", "color").value, "#ff0000");
        assert_eq!(of("look", "Shadow").kind, Kind::Toggle { on: "True".into(), off: "False".into() });
    }

    #[test]
    fn a_change_touches_nothing_but_its_value() {
        let (_dir, root) = mods_dir();
        let id = "plugins/my_mod.ini";
        let now = || fs::read_to_string(root.join(id)).unwrap();
        change(&root, id, "", "volume", "35").unwrap();
        assert_eq!(now(), INI.replace("volume = 80 ;", "volume = 35 ;"));
        change(&root, id, "", "volume", "80").unwrap();
        change(&root, id, "look", "name", "Another = one").unwrap();
        assert_eq!(now(), INI.replace("A name", "Another = one"));
        change(&root, id, "look", "name", "A name").unwrap();
        for (section, key, value) in [
            ("", "volume", "101"), ("", "volume", "loud"), ("", "volume", "NaN"), ("", "enabled", "2"), ("look", "name", "a\nb=1"),
            ("look", "color", "red ; blue"), ("look", "color", " red"), ("look", "item", "c"), ("", "not_there", "1"),
        ] {
            assert!(change(&root, id, section, key, value).is_err(), "{key}={value}");
        }
        assert!(change(&root, "plugins/../vise.ini", "", "x", "1").is_err());
        assert_eq!(now(), INI);
    }

    #[test]
    fn a_mod_can_describe_its_settings() {
        let (_dir, root) = mods_dir();
        fs::create_dir(root.join(FOLDER)).unwrap();
        fs::write(
            root.join(FOLDER).join("mine.json"),
            r#"{ "name": "Mine", "file": "plugins\\my_mod.ini", "settings": [
                { "key": "apply", "label": "Way", "type": "choice", "options": [{ "value": "1", "label": "One" }, { "value": "2" }] },
                { "section": "look", "key": "glow", "type": "toggle", "default": "false" },
                { "section": "new", "key": "size", "type": "number", "min": 1, "max": 5, "default": "2" },
                { "key": "bad=key" } ] }"#,
        )
        .unwrap();
        for (name, text) in [("broken.json", "{"), ("outside.json", r#"{ "name": "x", "file": "../../x.ini" }"#), ("own.json", r#"{ "name": "x", "file": "vise.ini" }"#)] {
            fs::write(root.join(FOLDER).join(name), text).unwrap();
        }
        let all = list(&root).unwrap();
        assert_eq!(all.len(), 4);
        assert_eq!(all.iter().filter(|m| m.problem.is_some()).count(), 3);
        let mine = all.iter().find(|m| m.name == "Mine").unwrap();
        assert_eq!(mine.settings.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Way", "Glow", "Size"]);
        let id = "plugins/my_mod.ini";
        change(&root, id, "", "apply", "2").unwrap();
        assert!(change(&root, id, "", "apply", "3").is_err());
        change(&root, id, "look", "glow", "true").unwrap();
        change(&root, id, "new", "size", "4").unwrap();
        let want = INI.replace("apply=1", "apply=2") + "glow=true\r\n[new]\r\nsize=4\r\n";
        assert_eq!(fs::read_to_string(root.join(id)).unwrap(), want);
    }

    #[test]
    fn mods_are_called_what_the_store_calls_them() {
        let (_dir, root) = mods_dir();
        for file in ["plugins/two.ini", "plugins/other/words.ini"] {
            fs::write(root.join(file), "a=1\n").unwrap();
        }
        let files = |list: &[&str]| list.iter().map(|p| serde_json::json!({ "path": p })).collect::<Vec<_>>();
        let store = serde_json::json!({ "schema": store::MANIFEST_SCHEMA, "items": {
            "pair": { "name": "Pair", "version": "1", "installed": 0, "files": files(&["plugins/my_mod.ini", "plugins/two.asi"]) },
            "one": { "name": "One", "version": "1", "installed": 0, "files": files(&["plugins/other.asi"]) } } });
        fs::write(root.join(store::MANIFEST), store.to_string()).unwrap();
        let names: Vec<String> = list(&root).unwrap().into_iter().map(|m| m.name).collect();
        assert_eq!(names, ["One", "Pair (My mod)", "Pair (Two)"]);
    }

    #[test]
    fn other_text_and_odd_files_are_left_alone() {
        let (_dir, root) = mods_dir();
        fs::write(root.join("plugins/wide.ini"), b"\xff\xfea\0=\x001\0").unwrap();
        let all = list(&root).unwrap();
        assert!(all.iter().find(|m| m.name == "Wide").unwrap().problem.is_some());
        assert_eq!(with_value("a=1", "", "b", "2").unwrap(), "a=1\nb=2\n");
        assert_eq!(with_value("\u{feff}[x]\na=1\n", "", "b", "2").unwrap(), "\u{feff}b=2\n[x]\na=1\n");
        assert_eq!(with_value("", "s", "b", "").unwrap(), "[s]\nb=\n");
        assert_eq!(with_value("a=\nb=1\n", "", "a", "é").unwrap(), "a=é\nb=1\n");
    }
}
