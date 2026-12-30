//! VIbeStation's library (github.com/Temerarious/Vibestation), for Tools >
//! VIbeStation: the player adds their own games, and gives them a name, a
//! description and a picture, which VIbeStation shows on the television.
//!
//! Which systems there are, what they open and which games are there comes
//! from VIbeStation itself (`vs5-host.exe --library`, from 0.2.0 on). What the
//! player says about a game goes into `VIbeStation5\library\games.json`, the
//! pictures beside it; the game files are never changed or deleted.
//!
//! The launcher names no games and no places to get them. A download is one
//! link the player typed in themselves.

use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::{AppHandle, Emitter, config::Config, mods};

/// Its id in the store.
pub const ID: &str = "vibestation";
const FOLDER: &str = "VIbeStation5";
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ANSWER: u64 = 32 << 20;
const MAX_PICTURE: usize = 1 << 20;
const MAX_GAME: u64 = 64 << 30;
const MAX_TITLE: usize = 120;
const MAX_DESCRIPTION: usize = 600;
/// Files that belong to a game on discs, beside the ones a system opens.
const PARTS: &[&str] = &["bin", "img", "sub", "ccd", "raw", "wav"];
/// Never taken from a link, whatever a system opens: these are programs.
const PROGRAMS: &[&str] = &["exe", "lnk", "pc", "bat", "cmd", "com", "msi", "scr", "ps1", "dll", "url"];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub installed: bool,
    /// It is there, but too old to answer.
    pub outdated: bool,
    pub systems: Vec<System>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct System {
    pub id: String,
    pub plays: String,
    pub emulator: String,
    pub extensions: Vec<String>,
    pub core_present: bool,
    pub missing_bios: Vec<String>,
    pub games_folder: PathBuf,
    pub games: Vec<Game>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub key: String,
    pub file: String,
    pub title: String,
    pub description: String,
    /// A file; [`picture`] gives it to the page.
    pub picture: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Answer {
    schema: u32,
    systems: Vec<System>,
}

/// What the player says about a game, as VIbeStation reads it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Details {
    title: String,
    description: String,
    picture: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct DetailsFile {
    games: BTreeMap<String, Details>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub key: String,
    /// Empty: its file's name.
    pub title: String,
    pub description: String,
    /// A new picture, as a JPEG the page made.
    pub picture: Option<Vec<u8>>,
    pub remove_picture: bool,
}

fn root(config: &Config) -> Result<PathBuf> {
    Ok(mods::runner(config)?.join(FOLDER))
}

fn ask(root: &Path) -> Result<Option<Vec<System>>> {
    let mut child = crate::process::command(root.join("vs5-host.exe"))
        .arg("--library")
        .arg(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Starting VIbeStation's program")?;
    let out = child.stdout.take().context("VIbeStation's answer")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        out.take(MAX_ANSWER).read_to_end(&mut bytes).map(|_| bytes)
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > ANSWER_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            bail!("VIbeStation did not answer.");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let bytes = reader.join().ok().context("VIbeStation's answer")??;
    // (Before 0.2.0 it ends at once, with nothing to say.)
    if !status.success() || bytes.is_empty() {
        return Ok(None);
    }
    let answer: Answer = serde_json::from_slice(&bytes).context("Reading VIbeStation's answer")?;
    Ok((answer.schema == 1).then_some(answer.systems))
}

pub fn view(config: &Config) -> Result<View> {
    let root = root(config)?;
    if !root.join("vs5-host.exe").is_file() {
        return Ok(View { installed: false, outdated: false, systems: Vec::new() });
    }
    let systems = ask(&root)?;
    Ok(View { installed: true, outdated: systems.is_none(), systems: systems.unwrap_or_default() })
}

fn system(config: &Config, id: &str) -> Result<System> {
    view(config)?.systems.into_iter().find(|s| s.id == id).context("VIbeStation does not have this system.")
}

fn library(config: &Config) -> Result<PathBuf> {
    Ok(root(config)?.join("library"))
}

fn picture_name(name: &str) -> bool {
    mods::safe_name(name) && Path::new(name).extension() == Some(OsStr::new("jpg"))
}

/// A game's picture for the page, as a `data:` address.
pub fn picture(config: &Config, name: &str) -> Result<String> {
    ensure!(picture_name(name), "That is not one of the library's pictures.");
    let mut bytes = Vec::new();
    File::open(library(config)?.join(name)).context("Opening the picture")?.take(MAX_PICTURE as u64).read_to_end(&mut bytes)?;
    Ok(crate::profiles::data_url("image/jpeg", &bytes))
}

fn load(file: &Path) -> Result<DetailsFile> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).with_context(|| format!("{} cannot be read, so nothing was changed.", file.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(DetailsFile::default()),
        Err(e) => Err(e).with_context(|| format!("Reading {}", file.display())),
    }
}

/// Keeps what the player says about a game.
pub fn edit(config: &Config, id: &str, edit: Edit) -> Result<()> {
    let system = system(config, id)?;
    ensure!(system.games.iter().any(|g| g.key == edit.key), "This game is not there any more.");
    save_details(&library(config)?, edit)
}

fn save_details(dir: &Path, edit: Edit) -> Result<()> {
    let title = edit.title.trim().to_owned();
    let description = edit.description.trim().to_owned();
    ensure!(title.chars().count() <= MAX_TITLE, "That name is too long.");
    ensure!(description.chars().count() <= MAX_DESCRIPTION, "That description is too long.");
    if let Some(bytes) = &edit.picture {
        ensure!(bytes.len() <= MAX_PICTURE && bytes.starts_with(&[0xff, 0xd8, 0xff]), "That picture cannot be used.");
    }
    fs::create_dir_all(dir).with_context(|| format!("Creating {}", dir.display()))?;
    let file = dir.join("games.json");
    let mut all = load(&file)?;
    let before = all.games.remove(&edit.key).unwrap_or_default();
    let mut now = Details { title, description, picture: before.picture.clone() };
    if edit.remove_picture {
        now.picture.clear();
    }
    if let Some(bytes) = &edit.picture {
        // A new name each time, so that nobody shows an old copy.
        use sha2::{Digest, Sha256};
        let sum = format!("{:x}", Sha256::new().chain_update(&edit.key).chain_update(bytes).finalize());
        now.picture = format!("{}.jpg", &sum[..20]);
        fs::write(dir.join(&now.picture), bytes).context("Saving the picture")?;
    }
    let picture = now.picture.clone();
    if now != Details::default() {
        all.games.insert(edit.key, now);
    }
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut temp, &all)?;
    temp.flush()?;
    temp.persist(&file).context("Saving the library")?;
    if before.picture != picture && picture_name(&before.picture) && !all.games.values().any(|d| d.picture == before.picture) {
        let _ = fs::remove_file(dir.join(&before.picture));
    }
    Ok(())
}

fn extension(name: &str) -> String {
    Path::new(name).extension().and_then(OsStr::to_str).unwrap_or_default().to_ascii_lowercase()
}

fn fits(system: &System, name: &str) -> bool {
    let ext = extension(name);
    system.extensions.contains(&ext) || (system.id != "pc" && PARTS.contains(&ext.as_str()))
}

fn wanted(system: &System) -> String {
    system.extensions.iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join(", ")
}

fn progress(app: &AppHandle, name: &str, bytes: u64, total: u64) {
    let _ = app.emit("station-progress", serde_json::json!({ "name": name, "bytes": bytes, "total": total }));
}

/// Copies `from` into `to`, telling how far it is, until `cancel`.
fn copy(app: &AppHandle, name: &str, mut from: impl Read, to: &mut File, total: u64, cancel: &AtomicBool) -> Result<u64> {
    let mut buffer = vec![0; 1 << 18];
    let mut done = 0_u64;
    let mut told = Instant::now();
    progress(app, name, 0, total);
    loop {
        ensure!(!cancel.load(Ordering::Relaxed), "Stopped. Nothing was added.");
        let read = from.read(&mut buffer).with_context(|| format!("Getting {name}"))?;
        if read == 0 {
            return Ok(done);
        }
        done += read as u64;
        ensure!(done <= MAX_GAME, "{name} is too large");
        to.write_all(&buffer[..read]).with_context(|| format!("Writing {name}"))?;
        if told.elapsed() > Duration::from_millis(200) {
            told = Instant::now();
            progress(app, name, done, total);
        }
    }
}

/// Copies the player's files into the system's folder. A PC program stays
/// where it is, with its other files; VIbeStation is told where that is.
pub fn add_files(app: &AppHandle, config: &Config, id: &str, files: &[PathBuf], cancel: &AtomicBool) -> Result<usize> {
    let system = system(config, id)?;
    let mut names = Vec::new();
    for file in files {
        let name = file.file_name().and_then(OsStr::to_str).context("A file has a name that cannot be used")?;
        ensure!(file.is_file(), "{name} is not there.");
        ensure!(fits(&system, name), "{name} is not a game for this system. It opens {}.", wanted(&system));
        let program = system.id == "pc" && extension(name) == "exe";
        let target = if program { format!("{}.pc", name[..name.len() - 4].trim_end()) } else { name.to_owned() };
        ensure!(!system.games_folder.join(&target).exists(), "{target} is there already.");
        names.push((file, target, program));
    }
    fs::create_dir_all(&system.games_folder)?;
    for (file, name, program) in &names {
        let mut temp = tempfile::NamedTempFile::new_in(&system.games_folder)?;
        if *program {
            writeln!(temp, "exe={}", file.display())?;
        } else {
            let from = File::open(file).with_context(|| format!("Opening {}", file.display()))?;
            let total = from.metadata()?.len();
            copy(app, name, from, temp.as_file_mut(), total, cancel)?;
        }
        temp.persist_noclobber(system.games_folder.join(name)).with_context(|| format!("Placing {name}"))?;
    }
    Ok(names.len())
}

/// A file name out of a link's answer or its address; a plain name only.
fn name_of(disposition: Option<&str>, url: &reqwest::Url) -> Option<String> {
    let decode = |s: &str| {
        let mut out = Vec::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
            match (bytes[i], hex) {
                (b'%', Some(b)) => {
                    out.push(b);
                    i += 3;
                }
                (b, _) => {
                    out.push(b);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    let told = disposition.and_then(|d| {
        let part = |p: &str| d.split(';').map(str::trim).find_map(|s| s.strip_prefix(p).map(str::to_owned));
        part("filename*=UTF-8''").map(|n| decode(&n)).or_else(|| part("filename=").map(|n| n.trim_matches('"').to_owned()))
    });
    let name = told.or_else(|| url.path_segments()?.next_back().map(decode))?;
    let name = name.trim().to_owned();
    (mods::safe_name(&name) && name.len() <= 200).then_some(name)
}

/// Gets the one file behind a link the player typed in.
pub fn add_link(app: &AppHandle, config: &Config, id: &str, link: &str, cancel: &AtomicBool) -> Result<String> {
    let system = system(config, id)?;
    ensure!(system.id != "pc", "PC games are added from this PC, not from a link.");
    let url = reqwest::Url::parse(link.trim()).ok().filter(|u| u.scheme() == "https" && u.host_str().is_some());
    let url = url.context("Type a whole link that starts with https://")?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("VIbe-launcher")
        .connect_timeout(Duration::from_secs(20))
        .timeout(None)
        .https_only(true)
        .build()
        .context("Preparing the download")?;
    let response = client.get(url).send().map_err(|e| e.without_url()).context("Reaching the link")?;
    ensure!(response.status().is_success(), "The link answered {}", response.status());
    let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok());
    ensure!(
        !header("content-type").is_some_and(|t| t.starts_with("text/html")),
        "This link opens a web page, not a file. Copy the link of the file itself."
    );
    let name = name_of(header("content-disposition"), response.url()).context("The link does not say what the file is called.")?;
    ensure!(
        fits(&system, &name) && !PROGRAMS.contains(&extension(&name).as_str()),
        "{name} is not a game for this system. It opens {}.",
        wanted(&system)
    );
    let target = system.games_folder.join(&name);
    ensure!(!target.exists(), "{name} is there already.");
    let total = response.content_length().unwrap_or(0);
    ensure!(total <= MAX_GAME, "{name} is too large");
    fs::create_dir_all(&system.games_folder)?;
    let mut temp = tempfile::NamedTempFile::new_in(&system.games_folder)?;
    let done = copy(app, &name, response, temp.as_file_mut(), total, cancel)?;
    ensure!(done > 0 && (total == 0 || done == total), "The download of {name} stopped early. Try again.");
    temp.persist_noclobber(&target).with_context(|| format!("Placing {name}"))?;
    Ok(name)
}

/// The folder a system's games are in, made if need be.
pub fn games_folder(config: &Config, id: &str) -> Result<PathBuf> {
    let folder = system(config, id)?.games_folder;
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// One change at a time, and a way to stop it.
#[derive(Clone, Default)]
pub struct Service {
    pub busy: Arc<std::sync::Mutex<()>>,
    pub cancel: Arc<AtomicBool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_system(dir: &Path, id: &str, extensions: &[&str]) -> System {
        System {
            id: id.into(),
            plays: String::new(),
            emulator: String::new(),
            extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
            core_present: true,
            missing_bios: Vec::new(),
            games_folder: dir.to_owned(),
            games: Vec::new(),
        }
    }

    fn some_edit(key: &str, title: &str) -> Edit {
        Edit { key: key.into(), title: title.into(), description: String::new(), picture: None, remove_picture: false }
    }

    #[test]
    fn what_is_said_about_a_game_is_kept_apart_from_it() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("library");
        let jpeg = vec![0xff, 0xd8, 0xff, 1];
        save_details(&dir, Edit { description: " About\nit ".into(), picture: Some(jpeg), ..some_edit("snes/a.sfc", " Mine ") }).unwrap();
        let a = load(&dir.join("games.json")).unwrap().games["snes/a.sfc"].clone();
        assert!(a.title == "Mine" && a.description == "About\nit" && picture_name(&a.picture) && dir.join(&a.picture).is_file());
        // The picture stays until it is taken away.
        save_details(&dir, some_edit("snes/a.sfc", "Other")).unwrap();
        assert_eq!(load(&dir.join("games.json")).unwrap().games["snes/a.sfc"].picture, a.picture);
        save_details(&dir, Edit { remove_picture: true, ..some_edit("snes/a.sfc", "") }).unwrap();
        assert!(load(&dir.join("games.json")).unwrap().games.is_empty() && !dir.join(&a.picture).exists());

        assert!(save_details(&dir, Edit { picture: Some(b"MZ".to_vec()), ..some_edit("x", "") }).is_err());
        assert!(save_details(&dir, some_edit("x", &"n".repeat(121))).is_err());
        fs::write(dir.join("games.json"), "{ broken").unwrap();
        assert!(save_details(&dir, some_edit("x", "n")).is_err());
        assert_eq!(fs::read(dir.join("games.json")).unwrap(), b"{ broken", "the player's file is not lost");
    }

    #[test]
    fn only_a_systems_own_files_fit() {
        let dir = Path::new("x");
        let discs = some_system(dir, "psx", &["cue", "chd"]);
        assert!(fits(&discs, "A game.CUE") && fits(&discs, "A game (Track 1).bin"));
        assert!(!fits(&discs, "setup.exe") && !fits(&discs, "cue") && !fits(&discs, "page.html"));
        assert!(!fits(&some_system(dir, "pc", &["exe", "lnk", "pc"]), "a.bin"));
    }

    #[test]
    fn a_links_file_has_a_plain_name() {
        let url = |s: &str| reqwest::Url::parse(s).unwrap();
        let page = url("https://example.com/files/My%20game.sfc?x=1");
        assert_eq!(name_of(None, &page).as_deref(), Some("My game.sfc"));
        assert_eq!(name_of(Some("attachment; filename=\"b.nes\""), &page).as_deref(), Some("b.nes"));
        assert_eq!(name_of(Some("attachment; filename=\"x\"; filename*=UTF-8''c%C3%A9.nes"), &page).as_deref(), Some("cé.nes"));
        for bad in ["..\\\\a.nes", "../a.nes", "a:b.nes", "CON", ""] {
            assert_eq!(name_of(Some(&format!("attachment; filename=\"{bad}\"")), &page), None, "{bad}");
        }
        assert_eq!(name_of(None, &url("https://example.com/..%5C..%5Ca.nes")), None);
        assert_eq!(name_of(None, &url("https://example.com/")), None);
    }
}
