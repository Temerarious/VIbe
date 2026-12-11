//! Updates from GitHub releases, for the launcher and the compatibility layer
//! apart, so either can be updated without the other:
//!
//! * the launcher from [`LAUNCHER_REPOSITORY`]'s latest release: its program,
//!   `VIbe-Launcher-<version>-x64.exe`, put in place of the running one;
//! * the layer from [`LAYER_REPOSITORY`]'s latest release: its files,
//!   `VIbe-Layer-<version>-x64.zip`, laid out as the VIbe folder and unpacked
//!   over it; the version it holds is written to [`LAYER_VERSION_FILE`] there.
//!   A VIbe folder cloned with git updates through git instead (`crate::update`).
//!
//! Every download is checked against its SHA-256 before it is used: the one
//! GitHub gives for the file, else the release's `SHA256SUMS.txt`. Without
//! either it is not used. Releases are read with Windows' own curl, unpacked
//! with its own tar and hashed with its own certutil: no networking library.

use crate::json::{self, Value};

pub const LAUNCHER_REPOSITORY: &str = "https://github.com/Temerarious/VIbe-Launcher";
pub const LAYER_REPOSITORY: &str = "https://github.com/Temerarious/VIbe";
const LAUNCHER_LATEST: &str = "https://api.github.com/repos/Temerarious/VIbe-Launcher/releases/latest";
const LAYER_LATEST: &str = "https://api.github.com/repos/Temerarious/VIbe/releases/latest";

/// The file in the VIbe folder that says which layer release it holds.
pub const LAYER_VERSION_FILE: &str = "VIbe-layer-version.txt";

/// This launcher's own version.
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The two parts that update apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Launcher,
    Layer,
}

impl Part {
    pub fn label(self) -> &'static str {
        match self {
            Part::Launcher => "Launcher",
            Part::Layer => "Compatibility layer",
        }
    }

    fn latest_url(self) -> &'static str {
        match self {
            Part::Launcher => LAUNCHER_LATEST,
            Part::Layer => LAYER_LATEST,
        }
    }

    pub fn repository(self) -> &'static str {
        match self {
            Part::Launcher => LAUNCHER_REPOSITORY,
            Part::Layer => LAYER_REPOSITORY,
        }
    }
}

/// A version as `1.2.3`, with what follows a `-` (a pre-release) kept apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub nums: [u32; 3],
    pub pre: String,
}

impl Version {
    /// From `v1.2.3`, `1.2`, `launcher-v1.2.3-beta.1` and the like: the first
    /// number on.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim();
        let from = s.find(|c: char| c.is_ascii_digit())?;
        let s = &s[from..];
        let (core, pre) = match s.split_once(['-', '+']) {
            Some((c, p)) => (c, p.to_owned()),
            None => (s, String::new()),
        };
        let mut nums = [0u32; 3];
        for (k, part) in core.split('.').enumerate() {
            if k >= 3 {
                break;
            }
            nums[k] = part.parse().ok()?;
        }
        Some(Version { nums, pre })
    }

    /// Whether `self` is newer than `than`: a higher number, or the same one
    /// out of pre-release.
    pub fn newer_than(&self, than: &Version) -> bool {
        match self.nums.cmp(&than.nums) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => self.pre.is_empty() && !than.pre.is_empty(),
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.nums[0], self.nums[1], self.nums[2])?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre)?;
        }
        Ok(())
    }
}

/// A file of a release.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Its SHA-256 as GitHub gives it (`digest: "sha256:…"`), lower case.
    pub sha256: Option<String>,
}

/// A release, as GitHub's answer gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    pub name: String,
    /// Its page on GitHub.
    pub page: String,
    /// When it was published (`2026-12-10T21:00:00Z`).
    pub published: String,
    /// What it says of itself.
    pub notes: String,
    pub assets: Vec<Asset>,
}

impl Release {
    /// The file this part updates from: the launcher's program, or the
    /// layer's zip (not a bundle with the launcher in it).
    pub fn file_for(&self, part: Part) -> Option<&Asset> {
        self.assets.iter().find(|a| {
            let n = a.name.to_lowercase();
            match part {
                Part::Launcher => n.starts_with("vibe-launcher") && n.ends_with(".exe"),
                Part::Layer => n.starts_with("vibe-layer") && n.ends_with(".zip"),
            }
        })
    }

    /// The release's checksums file, if it has one.
    pub fn sums(&self) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
    }
}

/// A release from GitHub's answer for one (`/releases/latest`); none for a
/// draft or an answer that is not one.
pub fn parse_release(text: &str) -> Option<Release> {
    let v = json::parse(text)?;
    if v.bool("draft") == Some(true) {
        return None;
    }
    let tag = v.str("tag_name")?.to_owned();
    let version = Version::parse(&tag)?;
    let assets = v
        .array("assets")
        .iter()
        .filter_map(|a: &Value| {
            let url = a.str("browser_download_url")?;
            Some(Asset {
                name: a.str("name")?.to_owned(),
                url: safe_https(url)?,
                size: a.num("size").unwrap_or(0.0) as u64,
                sha256: a.str("digest").and_then(|d| d.strip_prefix("sha256:")).filter(|h| is_sha256(h)).map(str::to_lowercase),
            })
        })
        .collect();
    Some(Release {
        name: v.str("name").filter(|n| !n.trim().is_empty()).unwrap_or(&tag).to_owned(),
        tag,
        version,
        page: v.str("html_url").and_then(safe_https).unwrap_or_default(),
        published: v.str("published_at").unwrap_or_default().to_owned(),
        notes: v.str("body").unwrap_or_default().replace("\r\n", "\n").trim().to_owned(),
        assets,
    })
}

/// An https address with nothing in it a command line could take otherwise.
fn safe_https(url: &str) -> Option<String> {
    let ok = url.starts_with("https://") && !url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '`' | '^' | '|'));
    ok.then(|| url.to_owned())
}

pub fn is_sha256(h: &str) -> bool {
    h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// A file's SHA-256 in a `SHA256SUMS.txt` (`<hash>  <name>` or `<hash> *<name>`).
pub fn sum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.trim().split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file.eq_ignore_ascii_case(name) && is_sha256(hash)).then(|| hash.to_lowercase())
    })
}

/// The hash in `certutil -hashfile <file> SHA256`'s answer (older Windows
/// writes it with spaces between the bytes).
pub fn certutil_hash(out: &str) -> Option<String> {
    out.lines().map(|l| l.split_whitespace().collect::<String>()).find(|l| is_sha256(l)).map(|l| l.to_lowercase())
}

/// What a look at a part's latest release found.
#[derive(Clone, Debug)]
pub enum Lookup {
    /// The repository has no release yet.
    NoRelease,
    /// What this PC has is the latest.
    UpToDate { latest: Release },
    /// A newer release is out; `have`: what this PC has, if it is known.
    Newer { latest: Release, have: Option<Version> },
    Failed(String),
}

impl Lookup {
    /// From the latest release and what this PC has.
    pub fn of(latest: Option<Release>, have: Option<&Version>) -> Lookup {
        match latest {
            None => Lookup::NoRelease,
            Some(r) => match have {
                Some(h) if !r.version.newer_than(h) => Lookup::UpToDate { latest: r },
                _ => Lookup::Newer { have: have.cloned(), latest: r },
            },
        }
    }

    pub fn newer(&self) -> Option<&Release> {
        match self {
            Lookup::Newer { latest, .. } => Some(latest),
            _ => None,
        }
    }
}

// ---- On Windows: reading, downloading, checking and putting in place ----

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn hidden(program: &str) -> Command {
        let mut c = Command::new(program);
        c.creation_flags(CREATE_NO_WINDOW);
        c
    }

    /// A part's latest release: none when the repository has none yet.
    pub fn latest(part: Part) -> Result<Option<Release>, String> {
        let out = hidden("curl.exe")
            .args(["-sL", "--proto", "=https", "--max-time", "20", "-H", "Accept: application/vnd.github+json", "-w", "\n%{http_code}", part.latest_url()])
            .output()
            .map_err(|e| format!("curl: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let (body, code) = text.rsplit_once('\n').unwrap_or((&text, ""));
        match code.trim() {
            "200" => parse_release(body).map(Some).ok_or_else(|| "GitHub's answer was not readable".into()),
            "404" => Ok(None),
            "403" | "429" => Err("GitHub asks to wait a while before asking again".into()),
            "" | "000" => Err("GitHub did not answer (is this PC online?)".into()),
            c => Err(format!("GitHub answered {c}")),
        }
    }

    /// The layer release the VIbe folder holds, from its version file.
    pub fn layer_have(root: &Path) -> Option<Version> {
        std::fs::read_to_string(root.join(LAYER_VERSION_FILE)).ok().and_then(|s| Version::parse(s.lines().next()?))
    }

    /// Where downloads wait until they are checked and used.
    pub fn updates_dir() -> PathBuf {
        crate::settings::local_home().unwrap_or_else(std::env::temp_dir).join("launcher-next").join("updates")
    }

    /// Downloads a part's file and checks it against its SHA-256; the file
    /// on this PC once it matches.
    pub fn fetch(release: &Release, part: Part, say: &dyn Fn(String)) -> Result<PathBuf, String> {
        let asset = release.file_for(part).ok_or_else(|| format!("release {} has no {} file", release.tag, part.label().to_lowercase()))?;
        let want = match &asset.sha256 {
            Some(h) => h.clone(),
            None => {
                let sums = release.sums().ok_or_else(|| format!("release {} gives no SHA-256 for {}: not used", release.tag, asset.name))?;
                say("Reading the release's checksums".into());
                let text = get(&sums.url)?;
                sum_for(&text, &asset.name).ok_or_else(|| format!("SHA256SUMS.txt does not list {}: not used", asset.name))?
            }
        };
        let dir = updates_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let file = dir.join(&asset.name);
        let part_file = dir.join(format!("{}.part", asset.name));
        say(format!("Downloading {} ({:.1} MB)", asset.name, asset.size as f64 / 1e6));
        let status = hidden("curl.exe")
            .args(["-sfL", "--proto", "=https", "--retry", "2", "--max-time", "1800", "-o"])
            .arg(&part_file)
            .arg(&asset.url)
            .status()
            .map_err(|e| format!("curl: {e}"))?;
        if !status.success() {
            let _ = std::fs::remove_file(&part_file);
            return Err(format!("the download did not finish (curl {})", status.code().unwrap_or(-1)));
        }
        say(format!("Checking {}'s SHA-256", asset.name));
        let have = sha256(&part_file)?;
        if have != want {
            let _ = std::fs::remove_file(&part_file);
            return Err(format!("{} is not the file the release lists (SHA-256 {have}, not {want}): deleted, not used", asset.name));
        }
        let _ = std::fs::remove_file(&file);
        std::fs::rename(&part_file, &file).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(file)
    }

    /// A small text from the web (a checksums file).
    fn get(url: &str) -> Result<String, String> {
        let out = hidden("curl.exe")
            .args(["-sfL", "--proto", "=https", "--max-time", "30", "--max-filesize", "1000000", url])
            .output()
            .map_err(|e| format!("curl: {e}"))?;
        if !out.status.success() {
            return Err(format!("{url} did not answer (curl {})", out.status.code().unwrap_or(-1)));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// A file's SHA-256, with Windows' own certutil.
    pub fn sha256(file: &Path) -> Result<String, String> {
        let out = hidden("certutil.exe").arg("-hashfile").arg(file).arg("SHA256").output().map_err(|e| format!("certutil: {e}"))?;
        certutil_hash(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| format!("certutil gave no SHA-256 for {}", file.display()))
    }

    /// Whether this launcher was built from sources (it runs from a `target`
    /// folder): such a one is updated by building, not from releases.
    pub fn built_from_sources() -> bool {
        std::env::current_exe().is_ok_and(|me| me.components().any(|c| c.as_os_str().eq_ignore_ascii_case("target")))
    }

    /// Puts the checked program in place of the running one (Windows lets a
    /// running program be renamed, not written over): the running one is
    /// kept as `<name>.old.exe` until the next start. The program to start.
    pub fn put_launcher(new: &Path) -> Result<PathBuf, String> {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let old = old_copy(&me);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&me, &old).map_err(|e| format!("{}: {e}", me.display()))?;
        if let Err(e) = std::fs::copy(new, &me) {
            let _ = std::fs::rename(&old, &me);
            return Err(format!("{}: {e}", me.display()));
        }
        Ok(me)
    }

    fn old_copy(me: &Path) -> PathBuf {
        let stem = me.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "VIbe-launcher-next".into());
        me.with_file_name(format!("{stem}.old.exe"))
    }

    /// Deletes the program an update left behind (at start, once it no longer runs).
    pub fn tidy_after_update() {
        if let Ok(me) = std::env::current_exe() {
            let _ = std::fs::remove_file(old_copy(&me));
        }
    }

    /// Unpacks the checked layer zip over the VIbe folder (with Windows' own
    /// tar, which keeps every file inside the folder), then writes down the
    /// version it holds.
    pub fn put_layer(zip: &Path, root: &Path, version: &Version, say: &dyn Fn(String)) -> Result<(), String> {
        let staging = updates_dir().join(format!("layer-{version}"));
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
        say("Unpacking the layer".into());
        let status = hidden("tar.exe").arg("-xf").arg(zip).arg("-C").arg(&staging).status().map_err(|e| format!("tar: {e}"))?;
        if !status.success() {
            return Err(format!("the zip could not be unpacked (tar {})", status.code().unwrap_or(-1)));
        }
        // A zip with the folder inside it: its contents are the layer.
        let mut from = staging.clone();
        if let Ok(rd) = std::fs::read_dir(&staging) {
            let items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            if let [only] = items.as_slice()
                && only.is_dir()
                && (only.join(".VIbe-root").is_file() || only.join("target").is_dir())
            {
                from = only.clone();
            }
        }
        say("Putting the layer's files in the VIbe folder".into());
        let status = hidden("robocopy.exe").arg(&from).arg(root).args(["/E", "/R:1", "/W:1", "/NFL", "/NDL", "/NJH", "/NJS", "/NP"]).status().map_err(|e| format!("robocopy: {e}"))?;
        // robocopy: 0 to 7 is success (files copied or not), 8 and up a failure.
        if status.code().is_none_or(|c| c >= 8) {
            return Err(format!("the files could not all be put in place (robocopy {})", status.code().unwrap_or(-1)));
        }
        std::fs::write(root.join(LAYER_VERSION_FILE), format!("{version}\n")).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&staging);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_people_expect() {
        let v = |s| Version::parse(s).unwrap();
        assert_eq!(v("v0.2.0").nums, [0, 2, 0]);
        assert_eq!(v("launcher-v1.2").nums, [1, 2, 0]);
        assert_eq!(v("1.2.3-beta.1").pre, "beta.1");
        assert!(v("v0.2.0").newer_than(&v("0.1.9")));
        assert!(v("0.10.0").newer_than(&v("0.9.0")));
        assert!(!v("0.1.0").newer_than(&v("0.1.0")));
        assert!(v("0.2.0").newer_than(&v("0.2.0-rc1")));
        assert!(!v("0.2.0-rc1").newer_than(&v("0.2.0")));
        assert!(Version::parse("latest").is_none());
        assert_eq!(v("v1.2.3-rc1").to_string(), "1.2.3-rc1");
    }

    const ANSWER: &str = r#"{"tag_name":"v0.2.0","name":"","draft":false,"html_url":"https://github.com/Temerarious/VIbe-Launcher/releases/tag/v0.2.0",
      "published_at":"2026-12-11T01:00:00Z","body":"Fixes\r\n- one",
      "assets":[
        {"name":"VIbe-Launcher-0.2.0-x64.exe","size":9381376,"browser_download_url":"https://github.com/Temerarious/VIbe-Launcher/releases/download/v0.2.0/VIbe-Launcher-0.2.0-x64.exe","digest":"sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"},
        {"name":"VIbe-Layer-0.2.0-x64.zip","size":5,"browser_download_url":"https://github.com/x/y/releases/download/v0.2.0/VIbe-Layer-0.2.0-x64.zip"},
        {"name":"VIbe-Launcher-and-Layer-0.2.0-x64.zip","size":5,"browser_download_url":"https://github.com/x/y/b.zip"},
        {"name":"SHA256SUMS.txt","size":5,"browser_download_url":"https://github.com/x/y/SHA256SUMS.txt"},
        {"name":"evil.exe","size":5,"browser_download_url":"file:///C:/Windows/calc.exe"}
      ]}"#;

    #[test]
    fn reads_githubs_release_and_picks_each_parts_file() {
        let r = parse_release(ANSWER).unwrap();
        assert_eq!(r.name, "v0.2.0", "an empty name falls back to the tag");
        assert_eq!(r.version.nums, [0, 2, 0]);
        assert_eq!(r.notes, "Fixes\n- one");
        assert_eq!(r.assets.len(), 4, "only https downloads are kept");
        let l = r.file_for(Part::Launcher).unwrap();
        assert_eq!(l.name, "VIbe-Launcher-0.2.0-x64.exe");
        assert_eq!(l.sha256.as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"));
        assert_eq!(r.file_for(Part::Layer).unwrap().name, "VIbe-Layer-0.2.0-x64.zip", "not the bundle");
        assert!(r.sums().is_some());
        assert!(parse_release(r#"{"tag_name":"v1.0.0","draft":true}"#).is_none());
    }

    #[test]
    fn reads_checksums_both_ways() {
        let h = "a".repeat(64);
        let sums = format!("{h}  VIbe-Layer-0.2.0-x64.zip\n{}  *other.exe\n", "b".repeat(64));
        assert_eq!(sum_for(&sums, "vibe-layer-0.2.0-x64.zip"), Some(h.clone()));
        assert_eq!(sum_for(&sums, "other.exe"), Some("b".repeat(64)));
        assert_eq!(sum_for(&sums, "missing.zip"), None);
        let new = format!("SHA256 hash of C:\\x.zip:\r\n{h}\r\nCertUtil: -hashfile command completed successfully.\r\n");
        assert_eq!(certutil_hash(&new), Some(h.clone()));
        let old = format!("SHA256 hash of file x.zip:\r\n{}\r\nCertUtil: done\r\n", h.as_bytes().chunks(2).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join(" "));
        assert_eq!(certutil_hash(&old), Some(h));
    }

    #[test]
    fn says_newer_only_when_it_is() {
        let r = parse_release(ANSWER).unwrap();
        assert!(Lookup::of(Some(r.clone()), Version::parse("0.1.0").as_ref()).newer().is_some());
        assert!(Lookup::of(Some(r.clone()), Version::parse("0.2.0").as_ref()).newer().is_none());
        assert!(Lookup::of(Some(r), None).newer().is_some(), "a layer of unknown version is offered the release");
        assert!(matches!(Lookup::of(None, None), Lookup::NoRelease));
    }
}
