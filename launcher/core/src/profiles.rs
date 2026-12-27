//! Profiles: the offline accounts the launcher keeps. Each one is the layer's
//! offline local user (no Xbox network, no Store access) under a name of its
//! own, with a data folder of its own: its saves, the title's own settings and
//! VIbe's `settings.ini`. The shader and pipeline caches are kept outside the
//! data folders (`paths.cacheDir`), so every profile shares them and loads as
//! fast as the others.
//!
//! The first profile is the account the launcher always had: its data folder
//! is the one in Game & Paths. The others get theirs beside it, in a
//! `profiles` folder. The profile the title starts under is the launcher's
//! data folder (`paths.dataDir`) and the name the title shows
//! (`Config::profile`, `VIbe_GAMERTAG`).
//!
//! The list is `profiles.json` beside the launcher's settings, and each
//! profile's picture is a copy in its `profile-pictures` folder.

use std::{
    collections::hash_map::RandomState,
    fs,
    hash::{BuildHasher, Hasher},
    io::Read,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::config::{ActiveProfile, Config};

const SCHEMA: &str = "vibe.profiles.v1";
const FILE: &str = "profiles.json";
/// The first profile: the launcher's offline account from before profiles.
pub const DEFAULT_ID: &str = "default";
/// Its name until the player gives it one: the layer's own.
const DEFAULT_NAME: &str = "Player";
/// The folder beside the first profile's data folder that holds the others'. Not
/// `profiles`: game mods keep their own files there (`natives.<version>.json`).
const FOLDER: &str = "player-profiles";
/// The pictures' folder, beside the launcher's settings.
const PICTURES: &str = "profile-pictures";
pub const MAX_NAME: usize = 24;
pub const MAX_DESCRIPTION: usize = 240;
const MAX_PICTURE: u64 = 4 << 20;
const MAX_PROFILES: usize = 32;
/// The picture types the page shows, by extension.
const PICTURE_TYPES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Profile {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    /// The picture's file name in [`PICTURES`].
    #[serde(default)]
    picture: Option<String>,
    data_dir: PathBuf,
    #[serde(default)]
    created: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Registry {
    schema: String,
    active: String,
    profiles: Vec<Profile>,
}

/// A profile as the Profiles tab shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The picture as a `data:` URL.
    pub picture: Option<String>,
    pub data_dir: PathBuf,
    /// The size of its saves, in bytes.
    pub saves_bytes: u64,
    /// Its newest save file, seconds since 1970 (0: none yet).
    pub last_saved: u64,
    pub created: u64,
    pub active: bool,
    /// The first profile, which can be renamed but not deleted.
    pub first: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesView {
    pub profiles: Vec<ProfileView>,
    pub active: String,
    /// Where new profiles' data folders go.
    pub folder: PathBuf,
}

/// What a change leaves: the list, the config the launcher keeps from now on
/// (its data folder and profile follow the active profile) and a message.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesChange {
    pub view: ProfilesView,
    pub config: Config,
    pub message: String,
}

/// A profile's name, description and picture, as the page sends them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileEdit {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// A new picture: an image file to copy.
    #[serde(default)]
    pub picture: Option<PathBuf>,
    /// Take the picture away (ignored with a new one).
    #[serde(default)]
    pub remove_picture: bool,
    /// For a new profile: copy VIbe's settings (`settings.ini`) from this
    /// profile, so it starts with the same graphics settings.
    #[serde(default)]
    pub copy_settings_from: Option<String>,
}

fn registry_path(base: &Path) -> PathBuf {
    base.join(FILE)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn first_profile(config: &Config) -> Profile {
    Profile {
        id: DEFAULT_ID.to_owned(),
        name: match config.profile.name.trim() {
            "" => DEFAULT_NAME.to_owned(),
            name => name.to_owned(),
        },
        description: String::new(),
        picture: None,
        data_dir: config.paths.data_dir.clone(),
        created: now(),
    }
}

/// The saved list, or one with the launcher's own account when there is none.
fn load(base: &Path, config: &Config) -> Result<Registry> {
    let path = registry_path(base);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Registry {
                schema: SCHEMA.to_owned(),
                active: DEFAULT_ID.to_owned(),
                profiles: vec![first_profile(config)],
            });
        }
        Err(e) => return Err(e).with_context(|| format!("Reading {}", path.display())),
    };
    let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let mut registry: Registry =
        serde_json::from_slice(json).with_context(|| format!("Reading {}", path.display()))?;
    ensure!(registry.schema == SCHEMA, "{} is not a {SCHEMA} file", path.display());
    if !registry.profiles.iter().any(|p| p.id == DEFAULT_ID) {
        registry.profiles.insert(0, first_profile(config));
    }
    if !registry.profiles.iter().any(|p| p.id == registry.active) {
        registry.active = DEFAULT_ID.to_owned();
    }
    Ok(registry)
}

fn save(base: &Path, registry: &Registry) -> Result<()> {
    fs::create_dir_all(base).with_context(|| format!("Creating {}", base.display()))?;
    let path = registry_path(base);
    let temp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(registry)?;
    fs::write(&temp, text).with_context(|| format!("Writing {}", temp.display()))?;
    fs::rename(&temp, &path).with_context(|| format!("Saving {}", path.display()))
}

/// The active profile follows the data folder in Game & Paths, should the
/// player have chosen another one there.
fn follow_config(registry: &mut Registry, config: &Config) -> bool {
    let active = registry.active.clone();
    let Some(profile) = registry.profiles.iter_mut().find(|p| p.id == active) else {
        return false;
    };
    if config.paths.data_dir.as_os_str().is_empty() || profile.data_dir == config.paths.data_dir {
        return false;
    }
    profile.data_dir = config.paths.data_dir.clone();
    true
}

/// Where new profiles' data folders go: beside the first profile's.
fn folder(registry: &Registry) -> PathBuf {
    let first = registry
        .profiles
        .iter()
        .find(|p| p.id == DEFAULT_ID)
        .map(|p| p.data_dir.clone())
        .unwrap_or_default();
    first.parent().map_or_else(|| PathBuf::from(FOLDER), |parent| parent.join(FOLDER))
}

/// A name without control characters, trimmed, of 1 to [`MAX_NAME`]
/// characters.
fn clean_name(name: &str) -> Result<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    ensure!(!name.is_empty(), "Give the profile a name.");
    ensure!(
        name.chars().count() <= MAX_NAME,
        "Keep the profile's name to {MAX_NAME} characters."
    );
    Ok(name.to_owned())
}

fn clean_description(text: &str) -> Result<String> {
    let text: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    let text = text.trim();
    ensure!(
        text.chars().count() <= MAX_DESCRIPTION,
        "Keep the description to {MAX_DESCRIPTION} characters."
    );
    Ok(text.to_owned())
}

/// An id from the name (`ana-2` when `ana` is taken).
fn new_id(name: &str, registry: &Registry) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug: String = if slug.is_empty() {
        format!("profile-{:x}", RandomState::new().build_hasher().finish() & 0xffff)
    } else {
        slug.chars().take(32).collect()
    };
    let taken = |id: &str| id == DEFAULT_ID || registry.profiles.iter().any(|p| p.id == id);
    if !taken(&slug) {
        return slug;
    }
    (2..)
        .map(|n| format!("{slug}-{n}"))
        .find(|id| !taken(id))
        .expect("an unused id")
}

fn picture_type(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    PICTURE_TYPES.iter().find(|(e, _)| *e == ext).map(|(_, mime)| *mime)
}

/// Whether the file's first bytes are those of `mime`.
fn looks_like(bytes: &[u8], mime: &str) -> bool {
    match mime {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "image/gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "image/webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        _ => false,
    }
}

/// A picture the player chose, read and checked.
struct Picture {
    bytes: Vec<u8>,
    ext: String,
}

fn read_picture(source: &Path) -> Result<Picture> {
    let mime = picture_type(source)
        .context("Choose a PNG, JPEG, WebP or GIF picture.")?;
    let size = fs::metadata(source)
        .with_context(|| format!("Reading {}", source.display()))?
        .len();
    ensure!(size <= MAX_PICTURE, "Choose a picture under 4 MB.");
    let mut bytes = Vec::with_capacity(size as usize);
    fs::File::open(source)
        .with_context(|| format!("Reading {}", source.display()))?
        .take(MAX_PICTURE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(looks_like(&bytes, mime), "That file is not a picture the launcher can show.");
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    Ok(Picture { bytes, ext })
}

/// Saves a checked picture for profile `id`: its file name.
fn store_picture(base: &Path, id: &str, picture: &Picture) -> Result<String> {
    let Picture { bytes, ext } = picture;
    let dir = base.join(PICTURES);
    fs::create_dir_all(&dir).with_context(|| format!("Creating {}", dir.display()))?;
    // A new name each time, so the page never shows an old copy.
    let name = format!("{id}-{:x}.{ext}", RandomState::new().build_hasher().finish() & 0xffff_ffff);
    fs::write(dir.join(&name), bytes).context("Saving the picture")?;
    Ok(name)
}

fn remove_picture(base: &Path, name: Option<&str>) {
    if let Some(name) = name.filter(|n| crate::mods::safe_name(n)) {
        let _ = fs::remove_file(base.join(PICTURES).join(name));
    }
}

/// `bytes` as a `data:` URL.
pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = format!("data:{mime};base64,");
    out.reserve(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(DIGITS[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn picture_url(base: &Path, name: Option<&str>) -> Option<String> {
    let name = name.filter(|n| crate::mods::safe_name(n))?;
    let path = base.join(PICTURES).join(name);
    let mime = picture_type(&path)?;
    let bytes = fs::read(&path).ok().filter(|b| b.len() as u64 <= MAX_PICTURE)?;
    Some(data_url(mime, &bytes))
}

/// The size of the saves in `data_dir` and the newest save's time: VIbe 1.0's
/// as long as there are none of 2.0's (which starts with a copy of them).
fn saves_of(data_dir: &Path) -> (u64, u64) {
    let own = crate::settings::base_data_dir(data_dir).join(crate::title::id()).join("saves");
    let saves = if own.is_dir() { own } else { data_dir.join(crate::title::id()).join("saves") };
    let mut total = 0;
    let mut newest = 0;
    let mut stack = vec![(saves, 0)];
    let mut seen = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 50_000 {
                return (total, newest);
            }
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() && depth < 8 {
                stack.push((entry.path(), depth + 1));
            } else if meta.is_file() {
                total += meta.len();
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                newest = newest.max(modified);
            }
        }
    }
    (total, newest)
}

fn view_of(base: &Path, registry: &Registry) -> ProfilesView {
    let profiles = registry
        .profiles
        .iter()
        .map(|p| {
            let (saves_bytes, last_saved) = saves_of(&p.data_dir);
            ProfileView {
                id: p.id.clone(),
                name: p.name.clone(),
                description: p.description.clone(),
                picture: picture_url(base, p.picture.as_deref()),
                data_dir: p.data_dir.clone(),
                saves_bytes,
                last_saved,
                created: p.created,
                active: p.id == registry.active,
                first: p.id == DEFAULT_ID,
            }
        })
        .collect();
    ProfilesView { profiles, active: registry.active.clone(), folder: folder(registry) }
}

/// `config` with the active profile's data folder and name.
fn config_for(registry: &Registry, config: &Config) -> Config {
    let mut config = config.clone();
    if let Some(profile) = registry.profiles.iter().find(|p| p.id == registry.active) {
        config.paths.data_dir = profile.data_dir.clone();
        config.profile = ActiveProfile { id: profile.id.clone(), name: profile.name.clone() };
    }
    config
}

fn change(base: &Path, registry: &Registry, config: &Config, message: String) -> ProfilesChange {
    ProfilesChange { view: view_of(base, registry), config: config_for(registry, config), message }
}

/// The profiles, the active one following Game & Paths.
pub fn view(base: &Path, config: &Config) -> Result<ProfilesChange> {
    let mut registry = load(base, config)?;
    if follow_config(&mut registry, config) && registry_path(base).exists() {
        save(base, &registry)?;
    }
    Ok(change(base, &registry, config, String::new()))
}

/// Adds a profile with a data folder of its own. It starts with no saves and,
/// when asked, with another profile's VIbe settings.
pub fn create(base: &Path, config: &Config, edit: &ProfileEdit) -> Result<ProfilesChange> {
    let mut registry = load(base, config)?;
    follow_config(&mut registry, config);
    ensure!(registry.profiles.len() < MAX_PROFILES, "The launcher keeps up to {MAX_PROFILES} profiles.");
    let name = clean_name(&edit.name)?;
    let description = clean_description(&edit.description)?;
    ensure!(
        !registry.profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&name)),
        "Another profile is already called {name}."
    );
    // Check the picture before anything is made.
    let picture = edit.picture.as_deref().map(read_picture).transpose()?;
    let id = new_id(&name, &registry);
    let data_dir = folder(&registry).join(&id);
    ensure!(
        data_dir.is_absolute(),
        "Choose the save data folder in Settings > Game & Paths first."
    );
    if data_dir.exists() {
        let empty = fs::read_dir(&data_dir).map(|mut d| d.next().is_none()).unwrap_or(false);
        ensure!(empty, "{} already exists. Choose another name.", data_dir.display());
    }
    let title = crate::config::data_dir(&data_dir)?.join(crate::title::id());
    fs::create_dir_all(&title).with_context(|| format!("Creating {}", title.display()))?;
    if let Some(from) = &edit.copy_settings_from
        && let Some(source) = registry.profiles.iter().find(|p| &p.id == from)
    {
        // 2.0's, and those of VIbe 1.0 that 2.0's begin with.
        for (from, to) in [
            (crate::settings::path(&source.data_dir), crate::settings::path(&data_dir)),
            (source.data_dir.join(crate::title::id()).join("settings.ini"), title.join("settings.ini")),
        ] {
            if from.is_file() {
                fs::create_dir_all(to.parent().context("Missing settings folder")?)?;
                fs::copy(&from, &to).context("Copying VIbe's settings")?;
            }
        }
    }
    let picture = picture.map(|p| store_picture(base, &id, &p)).transpose()?;
    registry.profiles.push(Profile {
        id,
        name: name.clone(),
        description,
        picture,
        data_dir,
        created: now(),
    });
    save(base, &registry)?;
    Ok(change(base, &registry, config, format!("Added the profile {name}.")))
}

/// Renames a profile, or changes its description or picture.
pub fn update(base: &Path, config: &Config, id: &str, edit: &ProfileEdit) -> Result<ProfilesChange> {
    let mut registry = load(base, config)?;
    follow_config(&mut registry, config);
    let name = clean_name(&edit.name)?;
    let description = clean_description(&edit.description)?;
    ensure!(
        !registry
            .profiles
            .iter()
            .any(|p| p.id != id && p.name.eq_ignore_ascii_case(&name)),
        "Another profile is already called {name}."
    );
    ensure!(registry.profiles.iter().any(|p| p.id == id), "That profile is gone. Refresh the list.");
    let new_picture = edit
        .picture
        .as_deref()
        .map(read_picture)
        .transpose()?
        .map(|p| store_picture(base, id, &p))
        .transpose()?;
    let profile = registry
        .profiles
        .iter_mut()
        .find(|p| p.id == id)
        .context("That profile is gone. Refresh the list.")?;
    profile.name = name.clone();
    profile.description = description;
    if new_picture.is_some() || edit.remove_picture {
        remove_picture(base, profile.picture.as_deref());
        profile.picture = new_picture;
    }
    save(base, &registry)?;
    Ok(change(base, &registry, config, format!("Saved the profile {name}.")))
}

/// Makes `id` the profile the title starts under.
pub fn select(base: &Path, config: &Config, id: &str) -> Result<ProfilesChange> {
    let mut registry = load(base, config)?;
    follow_config(&mut registry, config);
    let profile = registry
        .profiles
        .iter()
        .find(|p| p.id == id)
        .context("That profile is gone. Refresh the list.")?;
    let name = profile.name.clone();
    crate::config::data_dir(&profile.data_dir)?;
    fs::create_dir_all(profile.data_dir.join(crate::title::id()))
        .with_context(|| format!("Creating {}", profile.data_dir.display()))?;
    registry.active = id.to_owned();
    save(base, &registry)?;
    Ok(change(base, &registry, config, format!("The game now starts as {name}.")))
}

/// Takes a profile off the list and deletes its data folder: its saves and
/// settings. The first profile and the active one stay.
pub fn delete(base: &Path, config: &Config, id: &str) -> Result<ProfilesChange> {
    let mut registry = load(base, config)?;
    follow_config(&mut registry, config);
    if id == DEFAULT_ID {
        bail!("The first profile can be renamed but not deleted.");
    }
    if id == registry.active {
        bail!("Choose another profile to start the game with before you delete this one.");
    }
    let at = registry
        .profiles
        .iter()
        .position(|p| p.id == id)
        .context("That profile is gone. Refresh the list.")?;
    let profile = registry.profiles.remove(at);
    // Only a folder the launcher made for it, in the profiles folder.
    let ours = profile.data_dir.parent() == Some(folder(&registry).as_path())
        && profile.data_dir.file_name().and_then(|n| n.to_str()) == Some(profile.id.as_str());
    let mut message = format!("Deleted the profile {}.", profile.name);
    if ours {
        if profile.data_dir.exists() {
            fs::remove_dir_all(&profile.data_dir)
                .with_context(|| format!("Deleting {}", profile.data_dir.display()))?;
        }
    } else {
        message = format!(
            "Removed the profile {}. Its data folder was not one the launcher made, so it was kept: {}",
            profile.name,
            profile.data_dir.display()
        );
    }
    remove_picture(base, profile.picture.as_deref());
    save(base, &registry)?;
    Ok(change(base, &registry, config, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, PathBuf, Config) {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("launcher");
        let mut config = Config::default();
        config.paths.data_dir = temp.path().join("game").join("data");
        (temp, base, config)
    }

    fn edit(name: &str) -> ProfileEdit {
        ProfileEdit { name: name.into(), ..ProfileEdit::default() }
    }

    #[test]
    fn the_launchers_account_is_the_first_profile() {
        let (_temp, base, config) = setup();
        let change = view(&base, &config).unwrap();
        assert_eq!(change.view.profiles.len(), 1);
        let first = &change.view.profiles[0];
        assert!(first.first && first.active);
        assert_eq!(first.name, "Player");
        assert_eq!(first.data_dir, config.paths.data_dir);
        assert_eq!(change.config.paths.data_dir, config.paths.data_dir);
        assert!(!registry_path(&base).exists(), "only a change writes the list");
    }

    #[test]
    fn a_new_profile_gets_its_own_data_folder_beside_the_first() {
        let (temp, base, config) = setup();
        let title = config.paths.data_dir.join(crate::title::id());
        fs::create_dir_all(&title).unwrap();
        fs::write(title.join("settings.ini"), "frame_rate = 60\n").unwrap();
        let own = crate::settings::path(&config.paths.data_dir);
        fs::create_dir_all(own.parent().unwrap()).unwrap();
        fs::write(&own, "frame_rate = 30\n").unwrap();
        let mut new = edit("Ana Reyes");
        new.description = "Story run\nwith\tcars".into();
        new.copy_settings_from = Some(DEFAULT_ID.into());
        let change = create(&base, &config, &new).unwrap();
        let ana = change.view.profiles.iter().find(|p| p.name == "Ana Reyes").unwrap();
        assert_eq!(ana.id, "ana-reyes");
        assert_eq!(ana.description, "Story run with cars");
        assert_eq!(ana.data_dir, temp.path().join("game").join("player-profiles").join("ana-reyes"));
        let copied = ana.data_dir.join(crate::title::id()).join("settings.ini");
        assert_eq!(fs::read_to_string(copied).unwrap(), "frame_rate = 60\n");
        assert_eq!(fs::read_to_string(crate::settings::path(&ana.data_dir)).unwrap(), "frame_rate = 30\n");
        assert!(!ana.active);
        // Creating does not change which profile starts.
        assert_eq!(change.config.paths.data_dir, config.paths.data_dir);
        let again = create(&base, &config, &edit("ana reyes")).unwrap_err();
        assert!(format!("{again}").contains("already called"));
        let second = create(&base, &config, &edit("Ana: Reyes!")).unwrap();
        assert!(second.view.profiles.iter().any(|p| p.id == "ana-reyes-2"));
    }

    #[test]
    fn selecting_a_profile_moves_the_data_folder_and_name() {
        let (_temp, base, config) = setup();
        let made = create(&base, &config, &edit("Sam")).unwrap();
        let sam = made.view.profiles.iter().find(|p| p.name == "Sam").unwrap().clone();
        let change = select(&base, &made.config, &sam.id).unwrap();
        assert_eq!(change.config.paths.data_dir, sam.data_dir);
        assert_eq!(change.config.profile, ActiveProfile { id: sam.id.clone(), name: "Sam".into() });
        assert_eq!(change.view.active, sam.id);
        // Renaming the active profile renames the player in the game too.
        let renamed = update(&base, &change.config, &sam.id, &edit("Sam D.")).unwrap();
        assert_eq!(renamed.config.profile.name, "Sam D.");
        let back = select(&base, &renamed.config, DEFAULT_ID).unwrap();
        assert_eq!(back.config.paths.data_dir, config.paths.data_dir);
        assert_eq!(back.config.profile.name, "Player");
    }

    #[test]
    fn the_active_profile_follows_game_and_paths() {
        let (temp, base, config) = setup();
        create(&base, &config, &edit("Sam")).unwrap();
        let mut moved = config.clone();
        moved.paths.data_dir = temp.path().join("elsewhere");
        let change = view(&base, &moved).unwrap();
        let first = change.view.profiles.iter().find(|p| p.first).unwrap();
        assert_eq!(first.data_dir, moved.paths.data_dir);
    }

    #[test]
    fn deleting_takes_only_the_folder_the_launcher_made() {
        let (_temp, base, config) = setup();
        let made = create(&base, &config, &edit("Sam")).unwrap();
        let sam = made.view.profiles.iter().find(|p| p.name == "Sam").unwrap().clone();
        let saves = sam.data_dir.join(crate::title::id()).join("saves");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("slot"), "x").unwrap();
        assert!(delete(&base, &config, DEFAULT_ID).is_err());
        let active = select(&base, &config, &sam.id).unwrap();
        assert!(delete(&base, &active.config, &sam.id).is_err(), "not the active one");
        let back = select(&base, &active.config, DEFAULT_ID).unwrap();
        let gone = delete(&base, &back.config, &sam.id).unwrap();
        assert_eq!(gone.view.profiles.len(), 1);
        assert!(!sam.data_dir.exists());
        assert!(config.paths.data_dir.parent().unwrap().exists());
    }

    #[test]
    fn names_and_descriptions_are_cleaned_and_bounded() {
        assert_eq!(clean_name("  Two\tWords  ").unwrap(), "TwoWords");
        assert!(clean_name("   ").is_err());
        assert!(clean_name(&"x".repeat(MAX_NAME + 1)).is_err());
        assert!(clean_description(&"x".repeat(MAX_DESCRIPTION + 1)).is_err());
    }

    #[test]
    fn pictures_must_be_images_of_a_known_type() {
        let (temp, base, config) = setup();
        let fake = temp.path().join("fake.png");
        fs::write(&fake, "not a png").unwrap();
        let mut new = edit("Sam");
        new.picture = Some(fake);
        assert!(create(&base, &config, &new).is_err());
        let png = temp.path().join("me.PNG");
        fs::write(&png, b"\x89PNG\r\n\x1a\nrest").unwrap();
        new.picture = Some(png);
        let made = create(&base, &config, &new).unwrap();
        let sam = made.view.profiles.iter().find(|p| p.name == "Sam").unwrap();
        assert!(sam.picture.as_deref().unwrap().starts_with("data:image/png;base64,iVBORw0KGgpyZXN0"));
        let cleared = update(
            &base,
            &config,
            &sam.id,
            &ProfileEdit { name: "Sam".into(), remove_picture: true, ..ProfileEdit::default() },
        )
        .unwrap();
        assert!(cleared.view.profiles.iter().all(|p| p.picture.is_none()));
        assert_eq!(fs::read_dir(base.join(PICTURES)).unwrap().count(), 0);
    }

    #[test]
    fn data_urls_are_base64() {
        assert_eq!(data_url("text/plain", b"Man"), "data:text/plain;base64,TWFu");
        assert_eq!(data_url("text/plain", b"Ma"), "data:text/plain;base64,TWE=");
        assert_eq!(data_url("text/plain", b"M"), "data:text/plain;base64,TQ==");
    }
}
