//! A title's mods: files kept beside the title's data, each in a folder of
//! its own, and placed into the folder a build reads its mods from when
//! turned on.
//!
//! How mods come to work: the VTLE builds that have them read a `mods`
//! folder of their own when a title starts, and load what is in it. A
//! launcher only puts files there and takes them out again (a launcher of the
//! VTLE Project teams shows and empties those folders, and fetches one
//! trainer's file into them). So does this for those builds. For a VIbe
//! run the launcher names the folders of the mods turned on (`VIbe_MODS`),
//! and VIbe loads their programs before the title starts (`apps/VIbe`,
//! `mods.rs`); with no mod turned on a run is as it was.
//!
//! Getting mods: from the forge a VTLE build's community keeps its mods on
//! ([`FORGE`]): the repositories found there by "mod" and "trainer" are
//! listed, and a mod is fetched from its repository's newest release (a zip,
//! or its one program; never an .exe) and checked against the release's
//! SHA256SUMS.txt when it has one. A repository with no release file is taken
//! from its source: the default branch's archive, as it is (nothing to check
//! it by). An installed mod updates the same way, in one click. That build itself fetches no mods: it loads
//! what is in its mods folder, and that is where its community's come from.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Receiver;

use serde::{Deserialize, Serialize};

/// Shown over the download list, and before a mod is turned on.
pub const WARNING: &str = "Mods are other people's files. VIbe can't verify them: a mod can be a program, and a program \
    can do anything on this PC. Take them only from authors you trust.";

/// The forge a VTLE build's community keeps its mods on: its address is the
/// `forge` line of this PC's own file ([`crate::local`]). Shown as that
/// address (nothing when the file gives none). The folder names below are
/// data: the VTLE builds' own, credited to the VTLE Project teams.
pub const FORGE: Forge = Forge;

/// See [`FORGE`].
#[derive(Clone, Copy)]
pub struct Forge;

impl Forge {
    /// Whether this PC's file gives the forge's address.
    pub fn is_set(self) -> bool {
        crate::local::get("forge").is_some()
    }
}

impl std::fmt::Display for Forge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::local::get("forge").unwrap_or(""))
    }
}

/// Why nothing is fetched without the forge's address.
fn no_forge() -> String {
    let file = crate::local::file().map_or_else(|| "local.txt".to_owned(), |f| f.display().to_string());
    format!("no forge for mods is set: add a line forge=<its address> to {file}")
}
/// What its repositories are searched by.
const SEARCHES: [&str; 3] = ["q=mod&topic=true&limit=50", "q=mod&limit=50", "q=trainer&limit=50"];

/// One mod of a title.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Mod {
    pub name: String,
    /// The page it came from; empty: added from a file.
    pub from: String,
    /// Its folder's name under the title's mods folder.
    pub folder: String,
    pub enabled: bool,
    /// The files placed into the build's mods folder (paths within it), to
    /// take out again.
    pub placed: Vec<String>,
    /// Fetched, and its file matched the SHA-256 its release gives.
    pub checked: bool,
    /// What its page says it does (the store's description).
    pub about: String,
}

/// A title's mods and where they are placed.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct TitleMods {
    /// The build's mods folder; empty: none chosen, nothing is placed.
    pub target: String,
    pub list: Vec<Mod>,
}

/// The mods folders of builds that read one, to choose from.
pub fn known_targets() -> Vec<(&'static str, PathBuf)> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return Vec::new() };
    vec![
        ("VTLE builds (victory folder)", local.join("victory").join("mods")),
        ("VTLE builds (darner folder)", local.join("darner").join("mods")),
    ]
}

/// A mod's repository on the forge.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    /// `owner/name`.
    pub repo: String,
    pub about: String,
}

impl Listing {
    pub fn page(&self) -> String {
        format!("{FORGE}/{}", self.repo)
    }
}

/// `some-mod-name` as `Some mod name`.
fn title_of(slug: &str) -> String {
    let words = slug.trim_matches('/').replace(['-', '_'], " ");
    let mut c = words.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A JSON string's text from just after its opening quote, and what follows
/// its closing one.
fn string(rest: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &rest[i + 1..])),
            '\\' => match chars.next()?.1 {
                'n' | 'r' | 't' => out.push(' '),
                'u' => {
                    let hex: String = chars.by_ref().take(4).map(|(_, c)| c).collect();
                    out.push(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or(' '));
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Every value of the string field `key` in `json`, in order.
fn values(json: &str, key: &str) -> Vec<String> {
    let mark = format!("\"{key}\":\"");
    let mut all = Vec::new();
    let mut rest = json;
    while let Some(at) = rest.find(&mark) {
        let Some((value, after)) = string(&rest[at + mark.len()..]) else { break };
        all.push(value);
        rest = after;
    }
    all
}

/// Whether `repo` is an `owner/name` of the forge's kind.
fn plain_repo(repo: &str) -> bool {
    let ok = |s: &str| !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    repo.split_once('/').is_some_and(|(o, n)| ok(o) && ok(n))
}

/// The repositories a search of the forge answered with. Copies of the
/// forge's own VTLE build and of other builds are left out: they are not mods.
pub fn parse_search(json: &str) -> Vec<Listing> {
    let mark = "\"full_name\":\"";
    let mut all = Vec::new();
    let mut rest = json;
    while let Some(at) = rest.find(mark) {
        let Some((repo, after)) = string(&rest[at + mark.len()..]) else { break };
        rest = after;
        // Its description follows its name.
        let about = after.strip_prefix(",\"description\":\"").and_then(string).map(|(a, _)| a).unwrap_or_default();
        let name = repo.rsplit('/').next().unwrap_or("").to_lowercase();
        let build = name == "darner" || name.contains("--") || about.starts_with("Read-only copy") || about.starts_with("OUTDATED");
        if plain_repo(&repo) && !build && !all.iter().any(|l: &Listing| l.repo == repo) {
            all.push(Listing { repo, about });
        }
    }
    all
}

/// What a release's file must end with to be taken as a mod, the first
/// kind found winning. An .exe is never fetched.
const KINDS: [&str; 5] = [".zip", ".dll", ".asi", ".7z", ".rar"];

/// Of a repository's releases (the forge's answer, newest first): the newest
/// one's file to take, and its SHA256SUMS.txt if it has one. Only files of
/// the forge itself.
pub fn release_file(json: &str) -> Option<(String, Option<String>)> {
    let all = values(json, "browser_download_url");
    let ours: Vec<&String> = all.iter().filter(|u| u.starts_with(&format!("{FORGE}/"))).collect();
    // The newest release's files: those of the first file's folder.
    let folder = ours.first()?.rsplit_once('/')?.0;
    let newest: Vec<&String> = ours.iter().copied().filter(|u| u.rsplit_once('/').is_some_and(|(f, _)| f == folder)).collect();
    let file = KINDS.iter().find_map(|k| newest.iter().find(|u| u.to_lowercase().ends_with(k)))?;
    let sums = newest.iter().find(|u| u.ends_with("/SHA256SUMS.txt"));
    Some(((*file).clone(), sums.map(|s| (*s).clone())))
}

/// The SHA-256 a sums file gives for `name` (`<hex>  <name>` lines).
pub fn sum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hex, file) = l.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file == name && hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_lowercase())
    })
}

/// A file's SHA-256, by Windows' own certutil.
fn sha256(file: &Path) -> Result<String, String> {
    let out = hidden(Command::new("certutil.exe")).arg("-hashfile").arg(file).arg("SHA256").output().map_err(|e| format!("certutil: {e}"))?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.replace(' ', "").to_lowercase())
        .find(|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| "the file's SHA-256 could not be made".to_owned())
}

const AGENT: &str = "Mozilla/5.0 (compatible; VIbe-launcher)";

fn hidden(mut c: Command) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// A page's text.
pub fn fetch(url: &str) -> Result<String, String> {
    let out = hidden(Command::new("curl.exe"))
        .args(["-sfL", "--proto", "=https", "--max-time", "25", "--max-filesize", "8000000", "-A", AGENT, url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("the site did not answer (curl {})", out.status.code().unwrap_or(-1)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The forge's mods, read now.
pub fn fetch_list() -> Result<Vec<Listing>, String> {
    if !FORGE.is_set() {
        return Err(no_forge());
    }
    let mut all: Vec<Listing> = Vec::new();
    let mut failed = None;
    for q in SEARCHES {
        match fetch(&format!("{FORGE}/api/v1/repos/search?{q}")) {
            Ok(json) => {
                for l in parse_search(&json) {
                    if !all.iter().any(|a| a.repo == l.repo) {
                        all.push(l);
                    }
                }
            }
            Err(e) => failed = Some(e),
        }
    }
    match (all.is_empty(), failed) {
        (true, Some(e)) => Err(e),
        (true, None) => Err("the forge lists no mods".into()),
        _ => Ok(all),
    }
}

/// Fetches `url` into `dir` under the name the site gives it (at most 2 GB).
pub fn download(url: &str, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let out = hidden(Command::new("curl.exe"))
        .args(["-sfL", "--proto", "=https", "--max-time", "900", "--max-filesize", "2000000000", "-A", AGENT])
        .arg("--output-dir")
        .arg(dir)
        .args(["-OJ", "-w", "%{filename_effective}", url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("the download failed (curl {})", out.status.code().unwrap_or(-1)));
    }
    let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let name = Path::new(&name).file_name().ok_or("the site named no file")?.to_owned();
    let path = dir.join(name);
    if path.is_file() { Ok(path) } else { Err("the file did not arrive".into()) }
}

/// A name a folder can have.
pub fn safe(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')).collect();
    let s = s.trim().trim_matches('.').to_owned();
    if s.is_empty() { "mod".into() } else { s }
}

/// Where a title's mods are kept: `Mods\<title>` under the Vibe-Data folder,
/// or under the launcher's own folder when there is none.
pub fn folder(data_root: Option<&Path>, title: &str) -> PathBuf {
    let base = match data_root {
        Some(root) => root.join("Mods"),
        None => crate::settings::runs_dir().parent().map_or_else(std::env::temp_dir, Path::to_path_buf).join("mods"),
    };
    base.join(safe(title))
}

/// Every file under `dir`, as paths within it.
pub fn files(dir: &Path) -> Vec<PathBuf> {
    fn walk(at: &Path, base: &Path, all: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(at) else { return };
        for e in entries.flatten() {
            let p = e.path();
            // A link is not followed: a mod's folder holds files only.
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                walk(&p, base, all);
            } else if kind.is_file()
                && let Ok(rel) = p.strip_prefix(base)
            {
                all.push(rel.to_path_buf());
            }
        }
    }
    let mut all = Vec::new();
    walk(dir, dir, &mut all);
    all.sort();
    all
}

/// Takes `file` (an archive, or a mod's one file) in as a mod of the title
/// whose mods are kept in `mods_dir`: a folder of its own, a zip unpacked
/// into it. The mod starts turned off.
pub fn add_file(file: &Path, mods_dir: &Path, from: &str, taken: &[Mod]) -> Result<Mod, String> {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let base = safe(&stem);
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|m| m.folder.eq_ignore_ascii_case(&name)) || mods_dir.join(&name).exists() {
        name = format!("{base} {n}");
        n += 1;
    }
    let dir = mods_dir.join(&name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let zip = file.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip"));
    let done = if zip {
        // Windows' own tar reads zips; it leaves out paths that climb out of
        // the folder.
        hidden(Command::new("tar.exe"))
            .arg("-xf")
            .arg(file)
            .arg("-C")
            .arg(&dir)
            .output()
            .map_err(|e| format!("tar: {e}"))
            .and_then(|o| if o.status.success() { Ok(()) } else { Err("the zip could not be unpacked".to_owned()) })
    } else {
        let to = dir.join(file.file_name().ok_or("no file name")?);
        std::fs::copy(file, to).map(|_| ()).map_err(|e| e.to_string())
    };
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(Mod { name: title_of(&stem), from: from.to_owned(), folder: name, enabled: false, placed: Vec::new(), checked: false, about: String::new() })
}

/// Takes a mod's placed files out of the build's folder again.
pub fn take_out(m: &mut Mod, target: &Path) {
    for rel in m.placed.drain(..) {
        let p = target.join(&rel);
        let _ = std::fs::remove_file(&p);
        // Its folders too, where they are left empty.
        let mut dir = p.parent();
        while let Some(d) = dir.filter(|d| *d != target && d.starts_with(target)) {
            if std::fs::remove_dir(d).is_err() {
                break;
            }
            dir = d.parent();
        }
    }
}

/// Makes the build's mods folder hold what is turned on: each such mod's
/// files copied in (a file there that is not ours is left as it is), and
/// what is turned off taken out. Says what was done.
pub fn apply(mods: &mut [Mod], mods_dir: &Path, target: &Path) -> Result<String, String> {
    std::fs::create_dir_all(target).map_err(|e| format!("{}: {e}", target.display()))?;
    let (mut put, mut kept) = (0, 0);
    for m in mods.iter_mut() {
        take_out(m, target);
        if !m.enabled {
            continue;
        }
        let from = mods_dir.join(&m.folder);
        for rel in files(&from) {
            let to = target.join(&rel);
            if to.exists() {
                kept += 1;
                continue;
            }
            if let Some(d) = to.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::copy(from.join(&rel), &to).map_err(|e| format!("{}: {e}", to.display()))?;
            m.placed.push(rel.to_string_lossy().into_owned());
            put += 1;
        }
    }
    let on = mods.iter().filter(|m| m.enabled).count();
    let mut said = format!("{on} mod(s) on, {put} file(s) placed in {}", target.display());
    if kept > 0 {
        said.push_str(&format!("; {kept} file(s) already there were left as they are"));
    }
    Ok(said)
}

/// Removes a mod: its placed files, then its own folder.
pub fn remove(m: &mut Mod, mods_dir: &Path, target: Option<&Path>) {
    if let Some(t) = target {
        take_out(m, t);
    }
    if !m.folder.is_empty() {
        let _ = std::fs::remove_dir_all(mods_dir.join(&m.folder));
    }
}

/// What a fetch on its own thread came to: the mod taken in, or why not and
/// the page to open instead.
pub type Fetched = Result<Mod, (String, String)>;

/// The forge repository (`owner/name`) a mod came from, if it came from one.
pub fn repo_of(m: &Mod) -> Option<String> {
    let repo = m.from.strip_prefix(&format!("{FORGE}/"))?.trim_end_matches('/');
    plain_repo(repo).then(|| repo.to_owned())
}

/// A repository's default branch, from the forge's answer for it.
pub fn default_branch(json: &str) -> Option<String> {
    values(json, "default_branch").into_iter().next().filter(|b| !b.is_empty() && !b.contains(['/', '\\', '"', ' ']) && !b.starts_with('.'))
}

/// When a zip held one folder and nothing else, its contents brought up a level.
fn lift_single_folder(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    let [only] = items.as_slice() else { return };
    if !only.is_dir() {
        return;
    }
    let Ok(inner) = std::fs::read_dir(only) else { return };
    for e in inner.flatten() {
        let _ = std::fs::rename(e.path(), dir.join(e.file_name()));
    }
    let _ = std::fs::remove_dir(only);
}

/// Fetches the mod of the forge's repository `repo` from its newest release,
/// checks it against the release's sums when it has them, and takes it in.
pub fn get(repo: &str, mods_dir: &Path, taken: &[Mod]) -> Fetched {
    let page = format!("{FORGE}/{repo}");
    let fail = |why: String| (why, format!("{page}/releases"));
    if !FORGE.is_set() {
        let file = crate::local::file().map(|f| f.display().to_string()).unwrap_or_default();
        return Err((no_forge(), file));
    }
    if !plain_repo(repo) {
        return Err(fail("not a repository's name".into()));
    }
    let json = fetch(&format!("{FORGE}/api/v1/repos/{repo}/releases?limit=5")).map_err(fail)?;
    let Some((link, sums)) = release_file(&json) else {
        // No release file: its source, as the default branch has it.
        let about = fetch(&format!("{FORGE}/api/v1/repos/{repo}")).map_err(fail)?;
        let branch = default_branch(&about).ok_or_else(|| fail("it has no release file, and its default branch was not given".into()))?;
        let file = download(&format!("{FORGE}/{repo}/archive/{branch}.zip"), &mods_dir.join("_downloads")).map_err(fail)?;
        let mut m = add_file(&file, mods_dir, &page, taken).map_err(fail)?;
        let _ = std::fs::remove_file(&file);
        lift_single_folder(&mods_dir.join(&m.folder));
        m.name = title_of(repo.rsplit('/').next().unwrap_or(repo));
        m.checked = false;
        return Ok(m);
    };
    let file = download(&link, &mods_dir.join("_downloads")).map_err(fail)?;
    let mut checked = false;
    if let Some(sums) = sums {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(want) = sum_for(&fetch(&sums).map_err(fail)?, &name) {
            if sha256(&file).map_err(fail)? != want {
                let _ = std::fs::remove_file(&file);
                return Err(fail("the file does not match its release's SHA-256, and was deleted".into()));
            }
            checked = true;
        }
    }
    let mut m = add_file(&file, mods_dir, &page, taken).map_err(fail)?;
    m.name = title_of(repo.rsplit('/').next().unwrap_or(repo));
    m.checked = checked;
    Ok(m)
}

/// The forge's list as a thread of its own read it.
pub type ListRead = Result<Vec<Listing>, String>;

/// The mod manager's window: what it shows and what is under way.
#[derive(Default)]
pub struct Manager {
    /// The Get mods page instead of the title's own.
    pub getting: bool,
    pub filter: String,
    pub list: Option<ListRead>,
    pub list_rx: Option<Receiver<ListRead>>,
    pub work_rx: Option<Receiver<Fetched>>,
    /// The folder of the installed mod the fetch under way updates, if it
    /// is an update.
    pub updating: Option<String>,
    pub note: String,
    /// The description of the mod being fetched, kept with it once it is.
    pub fetching_about: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mods_repository_and_branch_are_read() {
        let m = Mod { from: format!("{FORGE}/someone/a-mod"), ..Default::default() };
        assert_eq!(repo_of(&m).as_deref(), Some("someone/a-mod"));
        assert_eq!(repo_of(&Mod::default()), None, "added from a file");
        assert_eq!(repo_of(&Mod { from: "https://elsewhere.example/x/y".into(), ..Default::default() }), None);
        assert_eq!(default_branch(r#"{"id":1,"default_branch":"main","name":"x"}"#).as_deref(), Some("main"));
        assert_eq!(default_branch(r#"{"default_branch":"../x"}"#), None);
        assert_eq!(default_branch(r#"{"default_branch":""}"#), None);
    }

    #[test]
    fn a_zip_of_one_folder_is_brought_up_a_level() {
        let dir = std::env::temp_dir().join(format!("vibe-mod-lift-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a-mod-main").join("scripts")).unwrap();
        std::fs::write(dir.join("a-mod-main").join("mod.asi"), b"x").unwrap();
        lift_single_folder(&dir);
        assert!(dir.join("mod.asi").is_file());
        assert!(dir.join("scripts").is_dir());
        assert!(!dir.join("a-mod-main").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_forges_search_gives_mods_and_not_copies_of_builds() {
        let json = r#"{"data":[{"id":1,"owner":{"login":"Draco"},"name":"TrainerX-darner","full_name":"Draco/TrainerX-darner","description":"A \"trainer\", as a mod","empty":false},
            {"full_name":"TrustNo1/Darner","description":"Darner is an emulator"},
            {"full_name":"github/codefloe.com--TrustNo1--Darner","description":"Read-only copy of x"},
            {"full_name":"jack/mod-sdk","description":""},{"full_name":"jack/mod-sdk","description":""},
            {"full_name":"../evil/x","description":""}]}"#;
        let all = parse_search(json);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0], Listing { repo: "Draco/TrainerX-darner".into(), about: "A \"trainer\", as a mod".into() });
        assert_eq!(all[1].page(), "https://forge.example/jack/mod-sdk");
    }

    #[test]
    fn the_newest_releases_zip_is_taken_with_its_sums_and_never_an_exe() {
        let new = "https://forge.example/a/b/releases/download/v2";
        let old = "https://forge.example/a/b/releases/download/v1";
        let json = format!(
            r#"[{{"assets":[{{"name":"SHA256SUMS.txt","browser_download_url":"{new}/SHA256SUMS.txt"}},{{"browser_download_url":"{new}/m.exe"}},
            {{"browser_download_url":"{new}/m-2.zip"}}]}},{{"assets":[{{"browser_download_url":"{old}/m-1.zip"}}]}}]"#
        );
        assert_eq!(release_file(&json), Some((format!("{new}/m-2.zip"), Some(format!("{new}/SHA256SUMS.txt")))));
        // Only an .exe, or a file kept elsewhere: nothing is taken.
        assert_eq!(release_file(&format!(r#"[{{"browser_download_url":"{new}/m.exe"}}]"#)), None);
        assert_eq!(release_file(r#"[{"browser_download_url":"https://elsewhere.example/m.zip"}]"#), None);
        let hex = "ab".repeat(32);
        assert_eq!(sum_for(&format!("{hex}  m-2.zip\n{hex} *other.zip\n"), "m-2.zip"), Some(hex.clone()));
        assert_eq!(sum_for(&format!("{hex}  m-2.zip\n"), "m-3.zip"), None);
    }

    #[test]
    fn a_mod_is_placed_when_on_and_taken_out_when_off() {
        let root = std::env::temp_dir().join(format!("vibe-mods-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (mods_dir, target, src) = (root.join("mods"), root.join("target"), root.join("trainer.dll"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&src, b"x").unwrap();
        let mut list = vec![add_file(&src, &mods_dir, "", &[]).unwrap()];
        assert_eq!(list[0].folder, "trainer");
        // One already there, not ours, stays.
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("other.dll"), b"y").unwrap();
        list[0].enabled = true;
        apply(&mut list, &mods_dir, &target).unwrap();
        assert!(target.join("trainer.dll").is_file());
        assert_eq!(list[0].placed, vec!["trainer.dll".to_owned()]);
        list[0].enabled = false;
        apply(&mut list, &mods_dir, &target).unwrap();
        assert!(!target.join("trainer.dll").exists());
        assert!(target.join("other.dll").is_file());
        remove(&mut list[0], &mods_dir, Some(&target));
        assert!(!mods_dir.join("trainer").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folders_name_is_made_safe() {
        assert_eq!(safe("../..\\evil:name"), "evilname");
        assert_eq!(safe("..."), "mod");
    }
}
