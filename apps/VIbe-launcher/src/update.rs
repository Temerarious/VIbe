//! Updates from VIbe's repository ([`REPOSITORY`]), through git: whether it
//! has new commits, which ones, and whether they can be taken as they are.
//! Git asks the remote of the branch checked out (`git fetch`), so a clone
//! of VIbe's repository updates from it; a folder whose remote is another
//! (a fork) is told so and updates from its own. Taking them (`git pull
//! --ff-only`, then a release build) is a job started from the Settings tab
//! (`crate::ui`).
//!
//! Also here: which of the programs VIbe needs but does not ship (git, Rust)
//! this PC has. Both are looked for on the PATH the launcher was started
//! with, then where their installers put them, so one installed while the
//! launcher runs is found too.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// VIbe's repository, where updates come from.
pub const REPOSITORY: &str = "https://github.com/Temerarious/VIbe";

/// Where the programs VIbe needs but does not ship are got: their makers' own
/// pages.
pub const GIT_PAGE: &str = "https://git-scm.com/downloads/win";
pub const RUST_PAGE: &str = "https://rustup.rs";

/// The programs VIbe needs that it does not ship: where each is and its
/// version; none where it was not found.
#[derive(Clone, Default)]
pub struct Programs {
    pub git: Option<(PathBuf, String)>,
    pub cargo: Option<(PathBuf, String)>,
}

/// What a look at the repository found.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    /// Git was not found.
    NoGit,
    /// The VIbe folder is not a clone made with git.
    NotAClone,
    /// The branch checked out follows no branch of a remote.
    NoUpstream { branch: String },
    /// The remote did not answer, or git could not compare.
    Failed { upstream: String, why: String },
    Known {
        branch: String,
        upstream: String,
        /// The remote's address, if it is not VIbe's repository.
        elsewhere: Option<String>,
        /// Commits the remote has that this folder does not.
        behind: u32,
        /// Commits this folder has that the remote does not.
        ahead: u32,
        /// Files git tracks that were changed here and not committed.
        changed: u32,
        /// The new commits, newest first ("hash subject"), at most 20.
        news: Vec<String>,
    },
}

impl Check {
    /// Whether `git pull --ff-only` takes the new commits as they are: the
    /// remote has some, and this folder no commits of its own.
    pub fn can_update(&self) -> bool {
        matches!(self, Check::Known { behind, ahead: 0, .. } if *behind > 0)
    }

    /// What was found, in a sentence or two.
    pub fn summary(&self) -> String {
        match self {
            Check::NoGit => "Git was not found: updates come through it (Programs VIbe needs, above).".into(),
            Check::NotAClone => format!(
                "This VIbe folder was not cloned with git, so it has no repository to update from. Clone it \
                 (git clone {REPOSITORY}.git) and choose that folder."
            ),
            Check::NoUpstream { branch } => format!(
                "The branch {branch} follows no branch of a remote. With VIbe's repository as origin (git remote add origin \
                 {REPOSITORY}.git), git push -u origin {branch} or git branch --set-upstream-to=origin/{branch} sets one."
            ),
            Check::Failed { upstream, why } => format!("Could not look at {upstream}: {why}"),
            Check::Known { branch, upstream, elsewhere, behind, ahead, changed, .. } => {
                let mut s = match (*behind, *ahead) {
                    (0, 0) => format!("Up to date with {upstream} (branch {branch})."),
                    (b, 0) => format!("{} in {upstream}: Update takes {}.", count(b, "new commit", "new commits"), if b == 1 { "it" } else { "them" }),
                    (0, a) => format!("Up to date. This folder has {} that {upstream} has not (git push sends them).", count(a, "commit", "commits")),
                    (b, a) => format!(
                        "{upstream} has {} and this folder {} of its own: they have to be put together by hand (git pull).",
                        count(b, "new commit", "new commits"),
                        count(a, "commit", "commits")
                    ),
                };
                if *changed > 0 {
                    s.push_str(&format!(
                        " {} changed here and not committed: git keeps the changes, but stops if a new commit changes the same file.",
                        count(*changed, "file", "files")
                    ));
                }
                if let Some(url) = elsewhere {
                    s.push_str(&format!(" Its remote is {url}, not VIbe's repository ({REPOSITORY}): updates come from there."));
                }
                s
            }
        }
    }
}

fn count(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What a look found: the programs, and the repository if it was asked about.
pub struct Found {
    pub programs: Programs,
    pub check: Option<Check>,
}

/// Looks on a thread of its own and calls `done` when it has (to draw the
/// window again). `repo`: the VIbe folder to check, and whether git may ask
/// for a sign-in (a check the user asked for) or must not (one at start).
pub fn look(repo: Option<(PathBuf, bool)>, done: impl Fn() + Send + 'static) -> Receiver<Found> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let programs = programs();
        let check = repo.map(|(root, ask)| match &programs.git {
            Some((git, _)) => check(git, &root, ask),
            None => Check::NoGit,
        });
        let _ = tx.send(Found { programs, check });
        done();
    });
    rx
}

fn programs() -> Programs {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let git_places = [env("ProgramFiles"), env("LOCALAPPDATA").map(|p| p.join("Programs"))]
        .into_iter()
        .flatten()
        .map(|p| p.join("Git").join("cmd").join("git.exe"));
    let cargo_places = [env("CARGO_HOME"), env("USERPROFILE").map(|p| p.join(".cargo"))]
        .into_iter()
        .flatten()
        .map(|p| p.join("bin").join("cargo.exe"));
    Programs { git: find("git", git_places), cargo: find("cargo", cargo_places) }
}

/// The first of `name` on the PATH and `places` that answers `--version`.
fn find(name: &str, places: impl Iterator<Item = PathBuf>) -> Option<(PathBuf, String)> {
    std::iter::once(PathBuf::from(name)).chain(places.filter(|p| p.is_file())).find_map(|p| {
        let v = run(command(&p, None).arg("--version"), Duration::from_secs(20)).ok()?;
        Some((p, v.lines().next()?.trim().to_owned()))
    })
}

fn check(git: &Path, root: &Path, ask: bool) -> Check {
    let git = |args: &[&str], secs: u64| {
        let mut c = command(git, Some(root));
        c.args(args);
        if !ask {
            // Git Credential Manager shows no sign-in window for this look.
            c.env("GCM_INTERACTIVE", "never");
        }
        run(&mut c, Duration::from_secs(secs))
    };
    match git(&["rev-parse", "--show-toplevel"], 20) {
        Ok(top) if same_folder(Path::new(&top), root) => {}
        _ => return Check::NotAClone,
    }
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"], 20).unwrap_or_else(|_| "HEAD".into());
    let Ok(upstream) = git(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"], 20) else {
        return Check::NoUpstream { branch };
    };
    if let Err(why) = git(&["fetch", "--quiet"], 120) {
        return Check::Failed { upstream, why };
    }
    let (ahead, behind) = match git(&["rev-list", "--left-right", "--count", "HEAD...@{u}"], 30).map(|s| counts(&s)) {
        Ok(Some(c)) => c,
        Ok(None) => return Check::Failed { upstream, why: "git gave no counts".into() },
        Err(why) => return Check::Failed { upstream, why },
    };
    let news = if behind > 0 {
        git(&["log", "--oneline", "--no-decorate", "-n", "20", "HEAD..@{u}"], 30)
            .map(|s| s.lines().map(str::to_owned).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let changed = git(&["status", "--porcelain", "--untracked-files=no"], 60)
        .map_or(0, |s| s.lines().filter(|l| !l.trim().is_empty()).count() as u32);
    // The address of the remote the branch follows.
    let elsewhere = git(&["config", "--get", &format!("branch.{branch}.remote")], 20)
        .and_then(|remote| git(&["remote", "get-url", &remote], 20))
        .ok()
        .filter(|url| !is_vibes(url));
    Check::Known { branch, upstream, elsewhere, behind, ahead, changed, news }
}

/// Whether a remote's address is VIbe's repository, as https or ssh, with or
/// without `.git`.
fn is_vibes(url: &str) -> bool {
    let plain = |u: &str| {
        let u = u.trim().to_lowercase();
        let u = u.strip_prefix("git@").map_or_else(|| u.clone(), |rest| rest.replacen(':', "/", 1));
        let u = u.split_once("://").map_or(u.as_str(), |(_, rest)| rest).to_owned();
        // A user name before the host (https://name@github.com/...).
        let u = u.split_once('@').filter(|(head, _)| !head.contains('/')).map_or(u.as_str(), |(_, host)| host).to_owned();
        u.trim_end_matches('/').trim_end_matches(".git").trim_end_matches('/').to_owned()
    };
    plain(url) == plain(REPOSITORY)
}

/// `git rev-list --left-right --count`'s "ahead<tab>behind".
fn counts(s: &str) -> Option<(u32, u32)> {
    let mut it = s.split_whitespace().map(str::parse::<u32>);
    match (it.next(), it.next(), it.next()) {
        (Some(Ok(a)), Some(Ok(b)), None) => Some((a, b)),
        _ => None,
    }
}

/// Whether git's top folder (with forward slashes) is the VIbe folder.
fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
    };
    norm(a) == norm(b)
}

fn command(program: &Path, dir: Option<&Path>) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new(program);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
    // No one would see a question at the console.
    c.env("GIT_TERMINAL_PROMPT", "0");
    if let Some(d) = dir {
        c.current_dir(d);
    }
    c
}

/// A program's output, or why it failed: git's "fatal:" or "error:" line, else
/// its last line. Ended after `limit`.
fn run(c: &mut Command, limit: Duration) -> Result<String, String> {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = c.spawn().map_err(|e| e.to_string())?;
    let id = child.id();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    match rx.recv_timeout(limit) {
        Ok(Ok(out)) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned()),
        Ok(Ok(out)) => Err(why(&String::from_utf8_lossy(&out.stderr)).unwrap_or_else(|| format!("exit code {}", out.status.code().unwrap_or(-1)))),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => {
            let _ = command(Path::new("taskkill"), None).args(["/T", "/F", "/PID", &id.to_string()]).status();
            Err(format!("no answer in {} s", limit.as_secs()))
        }
    }
}

fn why(stderr: &str) -> Option<String> {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.iter().find(|l| l.starts_with("fatal:") || l.starts_with("error:")).or(lines.last()).map(|l| (*l).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(behind: u32, ahead: u32, changed: u32) -> Check {
        Check::Known { branch: "main".into(), upstream: "origin/main".into(), elsewhere: None, behind, ahead, changed, news: Vec::new() }
    }

    #[test]
    fn knows_vibes_repository_by_any_of_its_addresses() {
        for url in [
            "https://github.com/Temerarious/VIbe",
            "https://github.com/Temerarious/VIbe.git",
            "https://github.com/temerarious/vibe/",
            "https://someone@github.com/Temerarious/VIbe.git",
            "git@github.com:Temerarious/VIbe.git",
            "ssh://git@github.com/Temerarious/VIbe.git",
        ] {
            assert!(is_vibes(url), "{url}");
        }
        assert!(!is_vibes("https://github.com/someone-else/VIbe.git"));
        assert!(!is_vibes("https://github.com/Temerarious/VIbe-fork"));
        let mut fork = known(0, 0, 0);
        if let Check::Known { elsewhere, .. } = &mut fork {
            *elsewhere = Some("https://github.com/someone-else/VIbe.git".into());
        }
        assert!(fork.summary().contains("not VIbe's repository"));
    }

    #[test]
    fn reads_gits_counts_and_reasons() {
        assert_eq!(counts("2\t5"), Some((2, 5)));
        assert_eq!(counts("0\t0\n"), Some((0, 0)));
        assert_eq!(counts("2"), None);
        assert_eq!(counts("x\t1"), None);
        let err = "remote: Repository not found.\nfatal: repository 'https://example.invalid/r.git/' not found\n";
        assert_eq!(why(err).as_deref(), Some("fatal: repository 'https://example.invalid/r.git/' not found"));
        assert_eq!(why("one\ntwo\n\n").as_deref(), Some("two"));
        assert_eq!(why("\n"), None);
    }

    #[test]
    fn compares_gits_top_folder_with_the_vibe_folder() {
        assert!(same_folder(Path::new("Q:/No/Such/VIbe"), Path::new(r"q:\no\such\VIbe\")));
        assert!(!same_folder(Path::new("Q:/No/Such"), Path::new(r"Q:\No\Such\VIbe")));
    }

    #[test]
    fn updates_only_when_the_new_commits_can_be_taken_as_they_are() {
        assert!(known(3, 0, 0).can_update());
        assert!(known(3, 0, 2).can_update());
        assert!(!known(0, 0, 0).can_update());
        assert!(!known(3, 1, 0).can_update());
        assert!(!Check::NotAClone.can_update());
        assert!(known(1, 0, 0).summary().starts_with("1 new commit in origin/main: Update takes it."));
        assert!(known(0, 0, 1).summary().contains("1 file changed here"));
        assert!(known(2, 1, 0).summary().contains("by hand"));
    }
}
