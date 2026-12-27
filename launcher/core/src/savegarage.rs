//! Save Garage (github.com/NotHGM/save-garage, GPL-3.0, by NotHGM and
//! CoreyLyu76): a save editor for a test title that reads and writes save
//! folders of the layout VIbe keeps. The launcher installs its portable
//! Windows release from GitHub, checks it against the release's SHA256SUMS,
//! starts its engine for the active profile's data folder and shows its page
//! in Tools > Save Garage. Save Garage runs as its own program; none of its
//! code is part of VIbe.
//!
//! The engine serves its page on 127.0.0.1 only, on a free port, behind a
//! token of this session's (`SAVEGARAGE_TOKEN`), and ends with the launcher:
//! it watches its standard input, a pipe the launcher holds
//! (`SAVEGARAGE_LIFELINE=stdin`). It finds the saves through `LARP_DATA_DIR`,
//! a name it knows for the data folder, and writes a save as a new
//! version beside the old one after a backup in its own data folder
//! (`%LOCALAPPDATA%\SaveGarage`). Its check for a running game knows other
//! programs, not VIbe's, so the launcher keeps the two apart: Save Garage does
//! not start while the game runs, and the game does not start while Save
//! Garage does.

use std::{
    collections::hash_map::RandomState,
    fs::{self, File},
    hash::{BuildHasher, Hasher},
    io::{self, Read, Seek, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{AppHandle, Emitter};

const REPO: &str = "NotHGM/save-garage";
pub const PAGE: &str = "https://github.com/NotHGM/save-garage";
/// The install, beside the launcher's settings.
const FOLDER: &str = "tools/save-garage";
/// The folder the release's zip holds.
const ROOT: &str = "SaveGarage";
const SUMS: &str = "SHA256SUMS.txt";
const MAX_ZIP: u64 = 512 << 20;
const MAX_UNPACKED: u64 = 2 << 30;
const MAX_ENTRIES: usize = 40_000;
/// Its own start, with our name for the folder it keeps changed saves in.
const START: &str = include_str!("savegarage_start.py");
/// How long the engine may take to open its address (its first start
/// compiles its Python files).
const START_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// What the Save Garage tab shows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The installed version, from its `build.json`.
    pub installed: Option<String>,
    pub folder: PathBuf,
    /// The page's address while the engine runs, with this session's token:
    /// the engine trades it for a cookie and drops it from the address.
    pub url: Option<String>,
    pub port: Option<u16>,
    /// The data folder the running engine edits.
    pub data_dir: Option<PathBuf>,
    pub page: &'static str,
}

/// The newest release, for Install and Update.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Latest {
    pub version: String,
    pub size: u64,
}

struct Running {
    child: Child,
    /// The engine's lifeline: it ends once this closes.
    stdin: Option<ChildStdin>,
    port: u16,
    token: String,
    data_dir: PathBuf,
}

/// The engine the launcher started, if any.
#[derive(Clone, Default)]
pub struct Service {
    running: Arc<Mutex<Option<Running>>>,
}

pub fn install_dir(base: &Path) -> PathBuf {
    base.join(FOLDER)
}

fn engine_paths(base: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let app = install_dir(base).join(ROOT).join("app");
    (
        app.join("python").join("python.exe"),
        app.join("engine").join("main.py"),
        app.join("build.json"),
    )
}

/// The installed version, when the install is whole.
pub fn installed(base: &Path) -> Option<String> {
    let (python, main, build) = engine_paths(base);
    if !python.is_file() || !main.is_file() {
        return None;
    }
    let text = fs::read(build).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&text).ok()?;
    json.get("version").and_then(|v| v.as_str()).map(str::to_owned)
}

fn progress(app: &AppHandle, stage: &str, bytes: u64, total: u64) {
    let _ = app.emit(
        "save-garage-progress",
        serde_json::json!({ "stage": stage, "bytes": bytes, "total": total }),
    );
}

fn release() -> Result<(String, GithubAsset, GithubAsset)> {
    let client = crate::github::client(Duration::from_secs(30))?;
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let response = crate::github::get(&client, &url)?;
    ensure!(response.status().is_success(), "GitHub answered {} for Save Garage's releases", response.status());
    let body = response.bytes().context("Reading Save Garage's release")?;
    let release: GithubRelease =
        serde_json::from_slice(&body).context("Reading Save Garage's release")?;
    let version = release.tag_name.trim_start_matches('v').to_owned();
    ensure!(
        !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'),
        "Save Garage's newest release has an unexpected name: {}",
        release.tag_name
    );
    let zip_name = format!("SaveGarage-{version}-windows-x64.zip");
    let mut zip = None;
    let mut sums = None;
    for asset in release.assets {
        if asset.name == zip_name {
            zip = Some(asset);
        } else if asset.name == SUMS {
            sums = Some(asset);
        }
    }
    let zip = zip.with_context(|| format!("Save Garage {version} has no {zip_name}"))?;
    let sums = sums.with_context(|| format!("Save Garage {version} has no {SUMS}"))?;
    ensure!(zip.size <= MAX_ZIP, "{zip_name} is too large");
    Ok((version, zip, sums))
}

/// The newest release on GitHub.
pub fn latest() -> Result<Latest> {
    let (version, zip, _) = release()?;
    Ok(Latest { version, size: zip.size })
}

/// The checksum `SHA256SUMS.txt` gives `name`.
fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn download(app: &AppHandle, asset: &GithubAsset, into: &Path) -> Result<(File, String)> {
    let client = crate::github::client(Duration::from_secs(15 * 60))?;
    let mut response = crate::github::get(&client, &asset.browser_download_url)?;
    ensure!(response.status().is_success(), "GitHub answered {} for {}", response.status(), asset.name);
    let total = response.content_length().unwrap_or(asset.size);
    let mut file = tempfile::tempfile_in(into).context("Preparing the download")?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    let mut done = 0_u64;
    loop {
        let read = response.read(&mut buffer).context("Downloading Save Garage")?;
        if read == 0 {
            break;
        }
        done += read as u64;
        ensure!(done <= MAX_ZIP, "{} is too large", asset.name);
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
        progress(app, "download", done, total);
    }
    file.rewind()?;
    Ok((file, format!("{:x}", hasher.finalize())))
}

/// Unpacks the release's `SaveGarage` folder into `to`.
fn unpack(app: &AppHandle, file: File, to: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(file).context("Reading Save Garage's zip")?;
    ensure!(archive.len() <= MAX_ENTRIES, "Save Garage's zip holds too many files");
    let mut unpacked = 0_u64;
    let count = archive.len() as u64;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(path) = entry.enclosed_name() else {
            bail!("Save Garage's zip has an unsafe path: {}", entry.name());
        };
        ensure!(
            path.components().next().is_some_and(|c| c.as_os_str() == ROOT),
            "Save Garage's zip has a file outside its folder: {}",
            entry.name()
        );
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            continue;
        }
        let out = to.join(&path);
        if entry.is_dir() {
            fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut target = File::create(&out).with_context(|| format!("Writing {}", out.display()))?;
        let copied = io::copy(&mut (&mut entry).take(MAX_UNPACKED - unpacked + 1), &mut target)?;
        unpacked += copied;
        ensure!(unpacked <= MAX_UNPACKED, "Save Garage's zip unpacks too large");
        progress(app, "unpack", index as u64 + 1, count);
    }
    Ok(())
}

impl Service {
    pub fn running(&self) -> bool {
        let mut guard = self.running.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_mut() {
            Some(run) => match run.child.try_wait() {
                Ok(None) => true,
                _ => {
                    *guard = None;
                    false
                }
            },
            None => false,
        }
    }

    pub fn status(&self, base: &Path) -> Status {
        let alive = self.running();
        let guard = self.running.lock().unwrap_or_else(|e| e.into_inner());
        let run = guard.as_ref().filter(|_| alive);
        Status {
            installed: installed(base),
            folder: install_dir(base),
            url: run.map(|r| format!("http://127.0.0.1:{}/?sg_token={}", r.port, r.token)),
            port: run.map(|r| r.port),
            data_dir: run.map(|r| r.data_dir.clone()),
            page: PAGE,
        }
    }

    /// Installs Save Garage's newest Windows release, or updates it.
    pub fn install(&self, app: &AppHandle, base: &Path) -> Result<String> {
        ensure!(!self.running(), "Close Save Garage before you update it.");
        let (version, zip, sums) = release()?;
        let folder = install_dir(base);
        let parent = folder.parent().context("No tools folder")?;
        fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;

        progress(app, "check", 0, 0);
        let client = crate::github::client(Duration::from_secs(60))?;
        let response = crate::github::get(&client, &sums.browser_download_url)?;
        ensure!(response.status().is_success(), "GitHub answered {} for {SUMS}", response.status());
        let text = response.text().context("Reading Save Garage's checksums")?;
        let expected = expected_sum(&text, &zip.name)
            .with_context(|| format!("{SUMS} has no checksum for {}", zip.name))?;

        let (file, actual) = download(app, &zip, parent)?;
        ensure!(
            actual == expected,
            "{} does not match its published checksum, so it was not installed.",
            zip.name
        );

        let staging = tempfile::tempdir_in(parent).context("Preparing the install")?;
        unpack(app, file, staging.path())?;
        let staged = staging.path().join(ROOT);
        ensure!(
            staged.join("app").join("python").join("python.exe").is_file()
                && staged.join("app").join("engine").join("main.py").is_file(),
            "Save Garage {version}'s zip is not the portable Windows build the launcher knows."
        );

        // Keep what was there until the new install is in place.
        let old = parent.join("save-garage.old");
        let _ = fs::remove_dir_all(&old);
        let had = folder.exists();
        if had {
            fs::rename(&folder, &old).context("Moving the old Save Garage aside")?;
        }
        let moved = fs::create_dir_all(&folder)
            .and_then(|()| fs::rename(&staged, folder.join(ROOT)));
        if let Err(error) = moved {
            let _ = fs::remove_dir_all(&folder);
            if had {
                let _ = fs::rename(&old, &folder);
            }
            return Err(error).context("Installing Save Garage");
        }
        let _ = fs::remove_dir_all(&old);
        progress(app, "done", 1, 1);
        Ok(format!("Installed Save Garage {version}."))
    }

    /// Starts the engine for `data_dir`, or gives the one already running
    /// for it. `log` takes its output.
    pub fn start(&self, base: &Path, data_dir: &Path, log: &Path) -> Result<Status> {
        if self.running() {
            let same = self
                .running
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .is_some_and(|r| r.data_dir == data_dir);
            if same {
                return Ok(self.status(base));
            }
            self.stop();
        }
        let (python, main, _) = engine_paths(base);
        ensure!(
            python.is_file() && main.is_file(),
            "Install Save Garage first."
        );
        ensure!(
            data_dir.join(crate::title::id()).is_dir(),
            "This profile has no saves yet. Play once to make some."
        );
        if let Some(kept) = crate::save_manager::save_garage_folder() {
            crate::save_manager::adopt_earlier(&kept).context("Moving Save Garage's backups")?;
        }
        let port = free_port()?;
        let token = new_token();
        if let Some(dir) = log.parent() {
            fs::create_dir_all(dir).with_context(|| format!("Creating {}", dir.display()))?;
        }
        let out = File::create(log).with_context(|| format!("Creating {}", log.display()))?;
        let err = out.try_clone()?;
        let mut command = crate::process::command(&python);
        command
            .arg("-c")
            .arg(START)
            .arg(&main)
            .arg("--no-browser")
            .arg("--port")
            .arg(port.to_string())
            .current_dir(install_dir(base).join(ROOT))
            // It knows the data folder by this name: so does VIbe's
            // launcher, for the profile the game starts as.
            .env("LARP_DATA_DIR", data_dir)
            .env("SAVEGARAGE_DESKTOP", "1")
            .env("SAVEGARAGE_TOKEN", &token)
            .env("SAVEGARAGE_LIFELINE", "stdin")
            .env("SAVEGARAGE_HOST", "127.0.0.1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env_remove("LARP_LINUX_DATA")
            .env_remove("SAVEGARAGE_DATA")
            .env_remove("SAVEGARAGE_ALLOW")
            .env_remove("SAVEGARAGE_NO_BROWSER")
            .stdin(Stdio::piped())
            .stdout(out)
            .stderr(err);
        let mut child = command.spawn().context("Starting Save Garage")?;
        let stdin = child.stdin.take();
        let started = Instant::now();
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        loop {
            if let Some(status) = child.try_wait()? {
                let tail = log_tail(log);
                bail!("Save Garage stopped as it started ({status}).{tail}");
            }
            if TcpStream::connect_timeout(&address, Duration::from_millis(250)).is_ok() {
                break;
            }
            if started.elapsed() > START_TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                let tail = log_tail(log);
                bail!("Save Garage did not open its page in {} seconds.{tail}", START_TIMEOUT.as_secs());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        *self.running.lock().unwrap_or_else(|e| e.into_inner()) = Some(Running {
            child,
            stdin,
            port,
            token,
            data_dir: data_dir.to_owned(),
        });
        Ok(self.status(base))
    }

    /// Lets the engine go as the launcher closes: its lifeline closes and it
    /// ends on its own.
    pub fn release(&self) {
        let run = self.running.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut run) = run {
            drop(run.stdin.take());
        }
    }

    /// Ends the engine: its lifeline closes, then, if it is still there after
    /// a moment, it is stopped.
    pub fn stop(&self) {
        let run = self.running.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut run) = run {
            drop(run.stdin.take());
            let until = Instant::now() + Duration::from_secs(5);
            while Instant::now() < until {
                if !matches!(run.child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = run.child.kill();
            let _ = run.child.wait();
        }
    }
}

fn free_port() -> Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context("Finding a free port")?;
    Ok(listener.local_addr()?.port())
}

/// 48 hex digits from the system's random seeds, as Save Garage's desktop
/// apps make theirs.
fn new_token() -> String {
    let mut hasher = Sha256::new();
    for _ in 0..4 {
        hasher.update(RandomState::new().build_hasher().finish().to_le_bytes());
    }
    hasher.update(std::process::id().to_le_bytes());
    hasher.update(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
            .to_le_bytes(),
    );
    format!("{:x}", hasher.finalize())[..48].to_owned()
}

/// The last lines of the engine's log, for an error.
fn log_tail(log: &Path) -> String {
    let text = fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let tail = lines[lines.len().saturating_sub(4)..].join(" / ");
    format!(" It said: {tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_are_read_from_the_release_list() {
        let sums = "b49364db28e8af1964241c4546ea71d33962f09e674db1070620084adb71f504  SaveGarage-1.66.0-linux-x64.tar.gz\n\
                    4F7FF907D3821F552A26F52E30BEA0E6DF57C78D6FA0426A6736DCA148786541 *SaveGarage-1.66.0-windows-x64.zip\n\
                    nothex  other.zip\n";
        assert_eq!(
            expected_sum(sums, "SaveGarage-1.66.0-windows-x64.zip").as_deref(),
            Some("4f7ff907d3821f552a26f52e30bea0e6df57c78d6fa0426a6736dca148786541")
        );
        assert_eq!(expected_sum(sums, "SaveGarage-1.66.0-windows-x64-setup.exe"), None);
        assert_eq!(expected_sum(sums, "other.zip"), None);
    }

    #[test]
    fn tokens_suit_save_garage() {
        let token = new_token();
        assert_eq!(token.len(), 48);
        assert!(token.chars().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(token, new_token());
    }

    #[test]
    fn only_a_whole_install_counts() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        assert_eq!(installed(base), None);
        let (python, main, build) = engine_paths(base);
        fs::create_dir_all(python.parent().unwrap()).unwrap();
        fs::create_dir_all(main.parent().unwrap()).unwrap();
        fs::write(&python, "").unwrap();
        fs::write(&build, r#"{"version": "1.66.0", "flavour": "windows"}"#).unwrap();
        assert_eq!(installed(base), None, "no engine");
        fs::write(&main, "").unwrap();
        assert_eq!(installed(base).as_deref(), Some("1.66.0"));
    }

    #[test]
    fn the_zip_must_hold_only_save_garages_folder() {
        let temp = tempfile::tempdir().unwrap();
        let zip_path = temp.path().join("sg.zip");
        let write = |names: &[&str]| {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            for name in names {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
        };
        let app = AppHandle::new(|_| {});
        write(&["SaveGarage/app/engine/main.py", "SaveGarage/README.txt"]);
        let to = temp.path().join("ok");
        unpack(&app, File::open(&zip_path).unwrap(), &to).unwrap();
        assert!(to.join("SaveGarage/app/engine/main.py").is_file());
        write(&["SaveGarage/README.txt", "elsewhere.txt"]);
        assert!(unpack(&app, File::open(&zip_path).unwrap(), &temp.path().join("bad")).is_err());
        write(&["SaveGarage/../../escape.txt"]);
        assert!(unpack(&app, File::open(&zip_path).unwrap(), &temp.path().join("bad2")).is_err());
    }
}
