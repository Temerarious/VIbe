//! Outside builds: other projects' builds of the same titles, listed as
//! buildwatch.online lists them. VIbe holds none of their code and downloads
//! none of their programs. For a project with public source, the launcher
//! fetches it with git into `Vibe-Data\Builds\<id>\source`, at the version the
//! user picks, and builds and starts it with the commands its creators give in
//! their README. Each step is shown before it runs, with the warning that VIbe
//! can't verify their files. Projects that ship only programs, or have their
//! own installer, are links.
//!
//! The way of listing projects with their requirements, build commands and
//! mods folder follows a launcher of the VTLE Project teams (its runner
//! list); none of its code is used.
//!
//! The list below is data: the names, links and commands are the projects'
//! own, as buildwatch.online and their READMEs give them, so the tab can find
//! and build them. Credit for each goes to the VTLE Project teams.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What every fetch, build and start of an outside build says first.
pub const WARNING: &str = "VIbe can't verify the files themselves, and can only build the programs based off of the \
                           instructions of their creators.";

/// The list the projects come from.
pub const BUILDWATCH: &str = "https://buildwatch.online/";
pub const BUILDWATCH_DATA: &str = "https://buildwatch.online/builds.js";

/// A program a project needs to be built, and its maker's page.
pub struct Need {
    pub name: &'static str,
    pub page: &'static str,
    /// How the launcher looks for it: a program on PATH, or a folder.
    pub look: Look,
}

pub enum Look {
    Program(&'static str),
    /// A folder under `%ProgramFiles(x86)%`.
    Under86(&'static str),
}

const GIT: Need = Need { name: "Git", page: "https://git-scm.com/downloads", look: Look::Program("git") };
const RUST: Need = Need { name: "Rust (rustup)", page: "https://rustup.rs", look: Look::Program("cargo") };
const MSVC: Need = Need {
    name: "Visual Studio Build Tools (Desktop development with C++)",
    page: "https://visualstudio.microsoft.com/visual-cpp-build-tools/",
    look: Look::Under86("Microsoft Visual Studio\\Installer\\vswhere.exe"),
};
const SDK: Need = Need {
    name: "Windows 10/11 SDK",
    page: "https://developer.microsoft.com/windows/downloads/windows-sdk/",
    look: Look::Under86("Windows Kits\\10\\bin"),
};
const NODE: Need = Need { name: "Node.js 20.19 or newer", page: "https://nodejs.org", look: Look::Program("node") };

const RUST_BUILD: &[Need] = &[GIT, RUST, MSVC];

/// One project, as buildwatch.online lists it, with its creators' steps.
pub struct Project {
    /// Its folder in `Vibe-Data\Builds`.
    pub id: &'static str,
    pub name: &'static str,
    pub author: &'static str,
    /// Its page, as buildwatch.online links it.
    pub page: &'static str,
    /// Where git fetches its source; none: no public source to build here.
    pub git: Option<&'static str>,
    pub needs: &'static [Need],
    /// Its README's build commands, run in its source folder.
    pub build: &'static [&'static str],
    /// Its README's command to start a title; `{game}` is the title's
    /// program. Empty: its README gives none (the start line can be set).
    pub run: &'static str,
    /// Where it loads mods from, if it does.
    pub mods: &'static str,
    /// What its README says that matters here.
    pub note: &'static str,
}

const fn link(id: &'static str, name: &'static str, author: &'static str, page: &'static str, note: &'static str) -> Project {
    Project { id, name, author, page, git: None, needs: &[], build: &[], run: "", mods: "", note }
}

/// The projects buildwatch.online lists, in its order. Their build and start
/// lines are their READMEs' as of 7 December 2026. One line of work is left
/// out ([`left_out`]): VIbe takes nothing from it.
static CATALOG: [Project; 21] = [
    Project {
        id: "larpcity",
        name: "larpcity",
        author: "gamingwithhomie",
        page: "https://github.com/gamingwithhomie/larp",
        git: Some("https://github.com/gamingwithhomie/larp.git"),
        needs: &[GIT, RUST, MSVC, SDK],
        build: &["cargo build --release -p larp"],
        run: "",
        mods: "",
        note: "Its README builds larp.exe for its own launcher's bin folder; set the start line from its docs.",
    },
    link("cnf", "CNF", "CNF", "https://fluxer.gg/4DO7J7CJ", "Shared on its own server; no public source."),
    Project {
        id: "oceandrive",
        name: "OceanDrive",
        author: "SpaYco",
        page: "https://oceanport.site/SpaYco/OceanDrive",
        git: Some("https://oceanport.site/SpaYco/OceanDrive.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release --locked -p victory"],
        run: "",
        mods: "%LOCALAPPDATA%\\victory\\mods",
        note: "Its README builds victory.exe; set the start line from its docs.",
    },
    link("gimzzy", "GIMZZY (3.0 update)", "GIMZZY", "https://discord.gg/CCP2ej65yg", "Shared on Discord; no public source."),
    link(
        "larp-dilih",
        "larp-dilih",
        "RicerBoy",
        "https://github.com/RicerBoy/DropItLikeItsHot/releases",
        "Released as a program with its own launcher; VIbe downloads no programs.",
    ),
    link(
        "victory-xmem",
        "VIctory-xmem",
        "lobomfz",
        "https://github.com/lobomfz/VIctory-xmem",
        "For Linux (AMD): it runs from its own scripts there.",
    ),
    Project {
        id: "darner",
        name: "Darner",
        author: "tyr0nsur",
        page: "{forge}/TrustNo1/Darner",
        git: Some("{forge}/TrustNo1/Darner.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release --locked -p darner"],
        run: "target\\release\\darner.exe play",
        mods: "%LOCALAPPDATA%\\darner\\mods",
        note: "Its README starts it with darner.exe play (play --help lists the options).",
    },
    Project {
        id: "revictory",
        name: "ReVIctory",
        author: "ReTerryDavis",
        page: "https://github.com/ReTerryDavis/ReVIctory",
        git: Some("https://github.com/ReTerryDavis/ReVIctory.git"),
        needs: RUST_BUILD,
        build: &["cargo build --locked --release -p victory"],
        run: "",
        mods: "%LOCALAPPDATA%\\revictory\\mods",
        note: "For AMD cards. Its mods load only with VICTORY_MODS=1; set the start line from its docs.",
    },
    link(
        "mandy",
        "mandy",
        "{mandy-author}",
        "{mandy-page}",
        "Has its own installer and launcher (Python, .NET, Vulkan SDK, LLVM); follow its README.",
    ),
    Project {
        id: "foxhound",
        name: "foxhound",
        author: "readmet3xt-lab",
        page: "https://github.com/readmet3xt-lab/foxhound",
        git: Some("https://github.com/readmet3xt-lab/foxhound.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release --locked -p victory"],
        run: "powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\play-foxhound.ps1 -Exe \"{game}\"",
        mods: "%LOCALAPPDATA%\\victory\\mods",
        note: "Its script takes -Dlss, -FrameGen and -SeriesS too.",
    },
    Project {
        id: "victory-ma",
        name: "VIctory-MA",
        author: "MahanYTT",
        page: "https://github.com/MahanYTT/VIctory-MA",
        git: Some("https://github.com/MahanYTT/VIctory-MA.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release --locked -p victory"],
        run: "target\\release\\victory.exe play \"{game}\"",
        mods: "%LOCALAPPDATA%\\victory\\mods",
        note: "",
    },
    Project {
        id: "leila",
        name: "Leila",
        author: "tshadofr",
        page: "https://github.com/tshadofr/Leila",
        git: Some("https://github.com/tshadofr/Leila.git"),
        needs: &[GIT, RUST, MSVC, NODE],
        build: &["powershell -NoProfile -ExecutionPolicy Bypass -File .\\scripts\\build.ps1"],
        run: "",
        mods: "",
        note: "Its build script applies its patches and builds one program; set the start line from its docs.",
    },
    link(
        "jaxe",
        "JAXE",
        "MrEikka",
        "{forge}/MrEikka/jaxe",
        "Released as a program with its own launcher (AMD); VIbe downloads no programs.",
    ),
    link(
        "vesper",
        "Vesper",
        "monte-alt",
        "https://github.com/monte-alt/vesper",
        "Released as a program with its own launcher (AMD); VIbe downloads no programs.",
    ),
    Project {
        id: "vividia",
        name: "VIvidia",
        author: "RedLightDOWN",
        page: "https://github.com/RedLightDOWN/VIvidia",
        git: Some("https://github.com/RedLightDOWN/VIvidia.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release -p victory"],
        run: "target\\release\\victory.exe run --execute \"{game}\" --console series-s",
        mods: "%LOCALAPPDATA%\\victory\\mods",
        note: "",
    },
    Project {
        id: "victory-lowmem",
        name: "victory-lowmem",
        author: "lmaoroflexe",
        page: "https://github.com/lmaoroflexe/victory-lowmem",
        git: Some("https://github.com/lmaoroflexe/victory-lowmem.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release -p victory"],
        run: "target\\release\\victory.exe play \"{game}\"",
        mods: "%LOCALAPPDATA%\\victory\\mods",
        note: "",
    },
    Project {
        id: "miranda",
        name: "Miranda",
        author: "OBERON-gg",
        page: "https://github.com/OBERON-gg/miranda",
        git: Some("https://github.com/OBERON-gg/miranda.git"),
        needs: RUST_BUILD,
        build: &[],
        run: "powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\play-nvidia.ps1 -Exe \"{game}\"",
        mods: "",
        note: "Its README gets NVIDIA's files with Get-NVIDIA-DLSS.cmd once, then starts with its play script.",
    },
    Project {
        id: "project-echidna",
        name: "Project Echidna",
        author: "fauxn9",
        page: "https://github.com/fauxn9/Project-Echidna",
        git: Some("https://github.com/fauxn9/Project-Echidna.git"),
        needs: RUST_BUILD,
        build: &["cargo build --locked --profile play -p {echidna-pkg} --features dlss"],
        run: "target\\play\\{echidna-pkg}.exe run \"{game}\" --execute --console series-s",
        mods: "",
        note: "Its Lua mods are set up from its F4 menu.",
    },
    link(
        "victory-bogdy",
        "VIctory Bogdy",
        "ByBogdy",
        "https://github.com/ByBogdy/victory-bogdy",
        "For AMD cards; build it from its own build guide.",
    ),
    Project {
        id: "victory-rtx3050-4gb",
        name: "VIctory-RTX3050-4gb",
        author: "ImTaneax",
        page: "https://github.com/ImTaneax/VIctory-RTX3050-4gb",
        git: Some("https://github.com/ImTaneax/VIctory-RTX3050-4gb.git"),
        needs: RUST_BUILD,
        build: &["cargo build --release --bin victory"],
        run: "target\\release\\victory.exe run \"{game}\" --execute",
        mods: "%LOCALAPPDATA%\\victory\\mods",
        note: "",
    },
    link("whiplash", "Whiplash", "DexNom Team", BUILDWATCH, "buildwatch.online gives no link for it."),
];

pub fn catalog() -> &'static [Project] {
    static FILLED: std::sync::OnceLock<Vec<Project>> = std::sync::OnceLock::new();
    FILLED.get_or_init(|| CATALOG.iter().filter_map(filled).collect())
}

/// The names in the catalog filled in from this PC's own file ([`crate::local`]).
const LOCAL: [&str; 4] = ["forge", "mandy-page", "mandy-author", "echidna-pkg"];

/// A project with its `{name}`s filled in; none when the file lacks one.
fn filled(p: &Project) -> Option<Project> {
    let fill = |t: &'static str| crate::local::fill(t, &LOCAL);
    let build: Option<Vec<&'static str>> = p.build.iter().map(|b| fill(b)).collect();
    let build = build?;
    let build: &'static [&'static str] = if build.iter().zip(p.build).all(|(a, b)| std::ptr::eq(*a, *b)) { p.build } else { Box::leak(build.into_boxed_slice()) };
    Some(Project {
        author: fill(p.author)?,
        page: fill(p.page)?,
        git: match p.git {
            Some(g) => Some(fill(g)?),
            None => None,
        },
        build,
        run: fill(p.run)?,
        ..*p
    })
}

/// Whether a requirement is installed.
pub fn have(need: &Need) -> bool {
    match need.look {
        Look::Program(p) => on_path(p),
        Look::Under86(rel) => std::env::var_os("ProgramFiles(x86)").is_some_and(|b| Path::new(&b).join(rel).exists()),
    }
}

fn on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|d| ["exe", "cmd", "bat"].iter().any(|x| d.join(format!("{program}.{x}")).is_file()))
}

/// Where a project's folders go: `Vibe-Data\Builds\<id>`, its source in
/// `source` there.
pub fn folder(data_root: &Path, id: &str) -> PathBuf {
    data_root.join("Builds").join(id)
}

/// `%NAME%` parts of a path from the environment.
pub fn expand(path: &str) -> PathBuf {
    let mut out = String::new();
    let mut rest = path;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                out.push_str(&std::env::var(name).unwrap_or_else(|_| format!("%{name}%")));
                rest = &after[b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    PathBuf::from(out)
}

/// A command line split as Windows programs take it: spaces part words,
/// double quotes keep them together.
pub fn split(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let (mut word, mut quoted, mut any) = (String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    words.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        words.push(word);
    }
    words
}

/// A command line as a program and its arguments, run in `dir`: a program
/// there (`target\release\x.exe`, `scripts\x.ps1`) is taken from there, any
/// other from PATH. `{game}` becomes `game`.
pub fn program_line(line: &str, dir: &Path, game: Option<&Path>) -> Option<(String, Vec<String>)> {
    let game = game.map(|g| g.display().to_string()).unwrap_or_default();
    let mut words = split(line).into_iter().map(|w| w.replace("{game}", &game));
    let first = words.next()?;
    let local = dir.join(&first);
    let program = if local.is_file() { local.display().to_string() } else { first };
    Some((program, words.collect()))
}

/// A version of a project: a branch or a tag.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Version {
    pub name: String,
    pub tag: bool,
    pub commit: String,
}

impl Version {
    /// How it is kept in the settings and shown.
    pub fn key(&self) -> String {
        format!("{} {}", if self.tag { "tag" } else { "branch" }, self.name)
    }
}

/// What git checks out for a version as the settings keep it (`branch x`,
/// `tag x`, or empty for the default branch), after a fetch.
pub fn rev_of(key: &str) -> String {
    match key.split_once(' ') {
        Some(("tag", name)) => format!("refs/tags/{name}"),
        Some(("branch", name)) => format!("refs/remotes/origin/{name}"),
        _ => "refs/remotes/origin/HEAD".into(),
    }
}

/// The versions `git ls-remote --symref <url>` printed: branches first (the
/// default one at the top), then tags, newest-looking first.
pub fn versions(text: &str) -> (Vec<Version>, Option<String>) {
    let mut head = None;
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("ref: refs/heads/") {
            head = rest.split('\t').next().map(str::to_owned);
            continue;
        }
        let Some((commit, name)) = line.split_once('\t') else { continue };
        let (name, tag) = if let Some(b) = name.strip_prefix("refs/heads/") {
            (b, false)
        } else if let Some(t) = name.strip_prefix("refs/tags/") {
            if t.ends_with("^{}") {
                continue;
            }
            (t, true)
        } else {
            continue;
        };
        out.push(Version { name: name.to_owned(), tag, commit: commit.chars().take(10).collect() });
    }
    out.sort_by(|a, b| {
        let first = |v: &Version| (v.tag, Some(&v.name) != head.as_ref());
        first(a).cmp(&first(b)).then_with(|| if a.tag { b.name.cmp(&a.name) } else { a.name.cmp(&b.name) })
    });
    (out, head)
}

/// Asks the project's host for its branches and tags, with git.
pub fn list_versions(git: &str, url: &str) -> Result<(Vec<Version>, Option<String>), String> {
    let out = hidden(Command::new(git))
        .args(["ls-remote", "--symref", url])
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().last().unwrap_or("git ls-remote failed").trim().to_owned());
    }
    Ok(versions(&String::from_utf8_lossy(&out.stdout)))
}

/// What buildwatch.online says about a project now.
#[derive(Clone, Default, Debug)]
pub struct Listed {
    pub name: String,
    pub author: String,
    pub url: String,
    /// Its picture, as buildwatch.online shows it.
    pub avatar: String,
    pub score: Option<u32>,
    pub status: String,
    pub vendor: String,
    pub os: String,
    pub verified: bool,
    pub updated: String,
    pub desc: String,
    /// Its measured figures, as buildwatch.online's `metrics` gives them
    /// (`"29"`, `"94%"`, `"N/A"`); empty when not given.
    pub fps: String,
    pub stability: String,
    pub graphics: String,
}

/// A link as one key: no scheme, `.git`, `/releases` or end slash, lower case.
pub fn same_link(url: &str) -> String {
    let u = url.trim().to_lowercase();
    let u = u.trim_start_matches("https://").trim_start_matches("http://");
    let u = u.trim_end_matches('/');
    let u = u.strip_suffix("/releases").unwrap_or(u);
    u.strip_suffix(".git").unwrap_or(u).to_owned()
}

/// The list in buildwatch.online's `builds.js` (`window.BUILDWATCH_DATA =
/// {...}`), read for the few fields shown. A project starts at a `"name"`
/// line followed by an `"author"` line.
pub fn parse_buildwatch(text: &str) -> Vec<Listed> {
    let mut out: Vec<Listed> = Vec::new();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut current: Option<(Listed, Vec<&str>)> = None;
    for (n, line) in lines.iter().enumerate() {
        let Some((key, value)) = field(line) else { continue };
        if key == "name" && lines.get(n + 1).and_then(|l| field(l)).is_some_and(|(k, _)| k == "author") {
            if let Some((l, _)) = current.take() {
                out.push(l);
            }
            current = Some((Listed { name: string(value), ..Default::default() }, vec!["name"]));
            continue;
        }
        let Some((l, seen)) = current.as_mut() else { continue };
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        match key {
            "url" => l.url = string(value),
            "avatar" => l.avatar = string(value),
            "author" => l.author = string(value),
            "score" => l.score = value.trim_end_matches(',').trim().parse().ok(),
            "status" => l.status = string(value),
            "vendor" => l.vendor = string(value),
            "os" => l.os = string(value),
            "verified" => l.verified = value.starts_with("true"),
            "updated" => l.updated = string(value),
            "desc" => l.desc = string(value),
            "fps" => l.fps = plain(value),
            "stability" => l.stability = plain(value),
            "graphics" => l.graphics = plain(value),
            _ => {}
        }
    }
    if let Some((l, _)) = current {
        out.push(l);
    }
    out
}

fn field(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('"')?;
    let end = rest.find('"')?;
    let value = rest[end + 1..].trim_start().strip_prefix(':')?.trim();
    Some((&rest[..end], value))
}

/// A JSON string or number (`"94%",` or `29,`) as text.
fn plain(value: &str) -> String {
    if value.starts_with('"') {
        return string(value);
    }
    let v = value.trim_end_matches(',').trim();
    if v.is_empty() || v.starts_with('{') || v.starts_with('[') || v == "null" { String::new() } else { v.to_owned() }
}

/// A JSON string value (`"…",`) as text.
fn string(value: &str) -> String {
    let Some(body) = value.strip_prefix('"') else { return String::new() };
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push(' '),
                Some('t') => out.push(' '),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(c);
                    }
                }
                Some(c) => out.push(c),
                None => break,
            },
            c => out.push(c),
        }
    }
    out
}

/// Reads buildwatch.online's list now, with Windows' own curl.
pub fn fetch_buildwatch() -> Result<Vec<Listed>, String> {
    let out = hidden(Command::new("curl.exe"))
        .args(["-sfL", "--max-time", "20", BUILDWATCH_DATA])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("buildwatch.online did not answer (curl {})", out.status.code().unwrap_or(-1)));
    }
    let list = parse_buildwatch(&String::from_utf8_lossy(&out.stdout));
    if list.is_empty() { Err("buildwatch.online's list was not readable".into()) } else { Ok(list) }
}

/// A build in the Builds tab: its place in buildwatch.online's ranking (none
/// when the list was not read, or does not list it), what VIbe knows of it,
/// and what the list says.
#[derive(Clone)]
pub struct Ranked {
    pub rank: Option<usize>,
    pub project: Option<&'static Project>,
    pub listed: Option<Listed>,
}

impl Ranked {
    /// What it is known by in the tab: its folder's name, else its link.
    pub fn key(&self) -> String {
        match (self.project, &self.listed) {
            (Some(p), _) => p.id.to_owned(),
            (None, Some(l)) => same_link(&l.url),
            (None, None) => String::new(),
        }
    }

    pub fn name(&self) -> &str {
        self.project.map_or_else(|| self.listed.as_ref().map_or("", |l| l.name.as_str()), |p| p.name)
    }

    pub fn author(&self) -> &str {
        match (self.project, &self.listed) {
            (Some(p), _) => p.author,
            (None, Some(l)) => &l.author,
            (None, None) => "",
        }
    }

    /// Its page: VIbe's link for it, else the list's.
    pub fn page(&self) -> Option<&str> {
        let page = self.project.map(|p| p.page).or_else(|| self.listed.as_ref().map(|l| l.url.as_str()))?;
        (page.starts_with("https://") && page != BUILDWATCH).then_some(page)
    }

    /// Where its download button goes: its source, fetched with git, for one
    /// built here; else its page, where its creators give their programs.
    pub fn source(&self) -> Option<&'static str> {
        self.project.and_then(|p| p.git)
    }

    /// Its picture: the list's (one of the site's own is given from the
    /// site's address), else its GitHub owner's.
    pub fn picture(&self) -> Option<String> {
        if let Some(l) = &self.listed {
            let a = l.avatar.trim();
            if a.starts_with("https://") {
                return Some(a.to_owned());
            }
            if !a.is_empty() && !a.contains(':') && !a.starts_with("//") {
                return Some(format!("{BUILDWATCH}{}", a.trim_start_matches('/')));
            }
        }
        let page = self.page()?;
        let owner = page.strip_prefix("https://github.com/")?.split('/').next().filter(|o| !o.is_empty())?;
        Some(format!("https://github.com/{owner}.png?size=128"))
    }
}

/// Whether VIbe leaves a listed project out: one line of work, known by the
/// owner in its link (data, as the list is).
fn left_out(url: &str) -> bool {
    same_link(url).starts_with("github.com/fxceless/")
}

/// The builds in buildwatch.online's order, each with its place in it, then
/// those VIbe knows that the list does not have. Without the list: VIbe's,
/// in the order the list had on 7 December 2026, with no places.
pub fn ranked(list: Option<&[Listed]>) -> Vec<Ranked> {
    let mut out = Vec::new();
    let catalog = catalog();
    let mut known = vec![false; catalog.len()];
    for (n, l) in list.unwrap_or_default().iter().enumerate() {
        if left_out(&l.url) {
            continue;
        }
        let at = catalog.iter().position(|p| same_link(p.page) == same_link(&l.url) || p.name.eq_ignore_ascii_case(&l.name));
        if let Some(i) = at {
            if known[i] {
                continue;
            }
            known[i] = true;
        }
        out.push(Ranked { rank: Some(n + 1), project: at.map(|i| &catalog[i]), listed: Some(l.clone()) });
    }
    for (p, _) in catalog.iter().zip(&known).filter(|(_, k)| !**k) {
        out.push(Ranked { rank: None, project: Some(p), listed: None });
    }
    out
}

/// Where a picture is kept once fetched: `%LOCALAPPDATA%\VIbe\launcher\pictures`.
pub fn picture_file(url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    crate::settings::local_home()
        .unwrap_or_else(std::env::temp_dir)
        .join("launcher")
        .join("pictures")
        .join(format!("{:016x}.img", h.finish()))
}

/// Fetches a picture to `to`, with Windows' own curl: 5 MB at most.
pub fn fetch_picture(url: &str, to: &Path) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = to.with_extension("part");
    let out = hidden(Command::new("curl.exe"))
        .args(["-sfL", "--proto", "=https", "--max-time", "20", "--max-filesize", "5000000", "-o"])
        .arg(&part)
        .arg(url)
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(format!("curl {}", out.status.code().unwrap_or(-1)));
    }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// No console window for a helper program.
fn hidden(mut c: Command) -> Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_project_has_its_own_folder_and_a_page() {
        let mut ids: Vec<&str> = catalog().iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), catalog().len());
        for p in catalog() {
            assert!(p.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{}", p.id);
            assert!(p.page.starts_with("https://"), "{}", p.name);
            assert!(p.build.is_empty() || p.git.is_some(), "{} builds with no source", p.name);
        }
        assert!(catalog().iter().any(|p| p.id == "darner" && p.git.is_some() && !p.build.is_empty()));
        assert!(!catalog().iter().any(|p| p.page.contains("fxceless")));
    }

    #[test]
    fn command_lines_split_as_windows_takes_them() {
        assert_eq!(split(r#"a "b c" d"#), ["a", "b c", "d"]);
        assert_eq!(split(r#"x -Exe """#), ["x", "-Exe", ""]);
        let (p, args) = program_line(r#"target\release\victory.exe play "{game}""#, Path::new("nowhere"), Some(Path::new("D:\\G\\g.exe"))).unwrap();
        assert_eq!(p, r"target\release\victory.exe");
        assert_eq!(args, ["play", r"D:\G\g.exe"]);
    }

    #[test]
    fn versions_put_the_default_branch_first() {
        let text = "ref: refs/heads/main\tHEAD\n\
                    1111111111aa\tHEAD\n\
                    2222222222bb\trefs/heads/dev\n\
                    1111111111aa\trefs/heads/main\n\
                    3333333333cc\trefs/tags/v1.0\n\
                    4444444444dd\trefs/tags/v1.0^{}\n\
                    5555555555ee\trefs/tags/v1.1\n\
                    6666666666ff\trefs/pull/7/head\n";
        let (v, head) = versions(text);
        assert_eq!(head.as_deref(), Some("main"));
        let names: Vec<String> = v.iter().map(Version::key).collect();
        assert_eq!(names, ["branch main", "branch dev", "tag v1.1", "tag v1.0"]);
        assert_eq!(rev_of(&v[2].key()), "refs/tags/v1.1");
        assert_eq!(rev_of(&v[1].key()), "refs/remotes/origin/dev");
    }

    #[test]
    fn buildwatch_entries_are_read_and_matched() {
        let text = r#"window.BUILDWATCH_DATA = {
  "updated": "2026-12-07T21:38:00Z",
  "projects": [
    {
      "name": "Darner",
      "author": "tyr0nsur",
      "score": 83,
      "status": "Playable",
      "vendor": "nvidia",
      "os": "windows",
      "verified": true,
      "url": "https://forge.example/TrustNo1/Darner",
      "updated": "2026-12-07T18:53:00Z",
      "desc": "Good \"fps\" \u2013 stable",
      "metrics": { "updated": "never" }
    },
    {
      "name": "vodka 0.5",
      "author": "skuza-oss",
      "score": 94,
      "metrics": {
        "story": "N/A",
        "stability": "94%",
        "graphics": "87%",
        "fps": 29
      }
    },
    {
      "name": "larp-dilih",
      "author": "RicerBoy",
      "score": 90,
      "url": "https://github.com/RicerBoy/DropItLikeItsHot/releases"
    }
  ]
};"#;
        let list = parse_buildwatch(text);
        assert_eq!(list.len(), 3);
        assert_eq!((list[1].fps.as_str(), list[1].stability.as_str(), list[1].graphics.as_str()), ("29", "94%", "87%"));
        assert_eq!(list[0].fps, "");
        let list: Vec<Listed> = list.into_iter().filter(|l| l.name != "vodka 0.5").collect();
        assert_eq!(list[0].score, Some(83));
        assert_eq!(list[0].updated, "2026-12-07T18:53:00Z");
        assert_eq!(list[0].desc, "Good \"fps\" \u{2013} stable");
        assert!(list[0].verified);
        assert_eq!(list[0].author, "tyr0nsur");
        let r = ranked(Some(&list));
        let score = |n: usize| (r[n].key(), r[n].listed.as_ref().and_then(|l| l.score));
        assert_eq!(score(0), ("darner".to_owned(), Some(83)));
        assert_eq!(score(1), ("larp-dilih".to_owned(), Some(90)));
    }

    #[test]
    fn the_builds_follow_the_ranking_and_leave_one_line_out() {
        let l = |name: &str, url: &str| Listed { name: name.into(), url: url.into(), ..Default::default() };
        let list = vec![
            l("Darner", "https://forge.example/TrustNo1/Darner"),
            l("hyphen", "https://github.com/fxceless/victory-fork"),
            l("Brand new", "https://github.com/someone/new-project"),
            l("Whiplash", "#"),
        ];
        let r = ranked(Some(&list));
        assert_eq!((r[0].rank, r[0].key()), (Some(1), "darner".to_owned()));
        assert_eq!((r[1].rank, r[1].name()), (Some(3), "Brand new"));
        assert!(r[1].project.is_none() && r[1].source().is_none());
        assert_eq!(r[1].picture().as_deref(), Some("https://github.com/someone.png?size=128"));
        assert_eq!((r[2].key(), r[2].page()), ("whiplash".to_owned(), None));
        let mut site = r[2].clone();
        site.listed.as_mut().unwrap().avatar = "favicon.png".into();
        assert_eq!(site.picture().as_deref(), Some("https://buildwatch.online/favicon.png"));
        assert_eq!(r.len(), 3 + catalog().len() - 2);
        assert!(r[3..].iter().all(|x| x.rank.is_none() && x.project.is_some()));
        assert_eq!(ranked(None).len(), catalog().len());
        assert!(ranked(None)[0].source().is_some());
    }

    #[test]
    fn paths_take_the_environment() {
        // SAFETY: tests here do not read this variable on other threads.
        unsafe { std::env::set_var("VIBE_BUILDS_TEST", r"C:\x") };
        assert_eq!(expand(r"%VIBE_BUILDS_TEST%\victory\mods"), PathBuf::from(r"C:\x\victory\mods"));
        assert_eq!(expand("50%"), PathBuf::from("50%"));
    }
}
