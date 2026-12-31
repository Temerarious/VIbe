//! The Mod Store: the public mod list of PortWatch, read on this PC, of
//! which the store shows the mods this project looked at and found to work
//! with VIbe.
//!
//! The launcher carries no names and no list of its own: only rules
//! (`store-rules.json`) that say how a mod is put in place. A rule's key is a
//! fingerprint of the mod's id and repository in the list ([`key_of`]), so a
//! listed mod whose repository changes is shown again only once it has been
//! looked at again. Names, categories and versions come from the list; the
//! download comes from the mod's own releases on GitHub, never from the list.
//! Mods of the user's own can be added in `mod-store/catalog.json` beside the
//! launcher's settings.
//!
//! VIbe's own projects have a tab of their own: the public repositories of
//! [`OWNER`]'s page on GitHub, but for VIbe itself. One can be installed once
//! it has a release and the rules say how it is put in place; until then the
//! store shows it and opens its page.
//!
//! GitHub is asked only about those projects and what is installed or being
//! installed. The store
//! downloads a mod and puts each file where that mod's loader looks for it:
//! the `mods` folder beside VIbe.exe (native mods and the ASI host there),
//! or VISE's plugin and script folders.
//!
//! Every file the store places is recorded, with its SHA-256, in
//! `vibe-mod-store.json` beside VIbe.exe. An update replaces exactly those
//! files, and removing a mod takes back only the files still as the store left
//! them. Settings files a mod's user may have edited are never overwritten.

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    header,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    AppHandle, Emitter,
    config::Config,
    github::{client, get_newer},
    mods,
};

/// The mod list: public data, read without telling the site anything.
const LIST_URL: &str = "https://portwatch-vi.xyz/data/mods.json";
const LIST_SCHEMA: &str = "vibe.mod-list.v1";
/// How long the list is reused before it is read again.
const LIST_FRESH_SECS: u64 = 6 * 3600;
const MAX_LIST: u64 = 16 << 20;
const RULES_SCHEMA: &str = "vibe.mod-rules.v1";
const RULES: &str = include_str!("store-rules.json");
const CATALOG_SCHEMA: &str = "vibe.mod-store.v1";
pub(crate) const MANIFEST_SCHEMA: &str = "vibe.mod-store-installed.v1";
pub(crate) const MANIFEST: &str = "vibe-mod-store.json";
const STAGING: &str = ".vibe-store-tmp";
/// Whose projects are VIbe's own.
const OWNER: &str = "Temerarious";
/// The names this program itself has there. They are not mods.
const THIS: [&str; 2] = ["VIbe", "GraVIty"];
const OWN_SCHEMA: &str = "vibe.own-projects.v1";
/// The category of VIbe's own projects. No other mod can be in it.
const OWN: &str = "vibe";
/// How long a release lookup is reused before the store asks GitHub again.
const FRESH_SECS: u64 = 3600;
const MAX_ASSET: u64 = 1 << 30;
const MAX_ENTRY: u64 = 512 << 20;
const MAX_TOTAL: u64 = 2 << 30;
const MAX_ENTRIES: usize = 20_000;
/// The store's categories: the list's own, in its order, without launchers.
pub const CATEGORIES: &[&str] = &["menus", "multiplayer", "hooks", "graphics", "fixes", "fun", "other"];
/// A mod of the user's own catalog that names no category of the store's.
const DEFAULT_CATEGORY: &str = "other";
/// Files a mod's user edits: kept when present, never overwritten.
const SETTINGS: &[&str] = &[
    "*.ini", "*.cfg", "*.json", "*.toml", "*.yaml", "*.yml", "*.txt", "*.tsv", "*.csv", "*.log",
];

// ---------------------------------------------------------------------------
// The catalog
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalog {
    schema: String,
    #[serde(default)]
    components: Vec<Entry>,
    #[serde(default)]
    mods: Vec<Entry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    name: String,
    #[serde(default)]
    author: String,
    /// `owner/name` on GitHub.
    repo: String,
    #[serde(default)]
    summary: String,
    /// What this mod needs: `vise`, `vicehook`, or for one of VIbe's own another of them.
    #[serde(default)]
    needs: Vec<String>,
    /// For a loader itself: which of the needs it meets.
    #[serde(default)]
    provides: Option<String>,
    /// A mod without releases: the files of this branch.
    #[serde(default)]
    branch: Option<String>,
    /// Release asset names to download (`*` wildcards). Default: the zip.
    #[serde(default)]
    assets: Vec<String>,
    /// A file whose folder in the download is the mod's root.
    #[serde(default)]
    root: Option<String>,
    /// Files of the download that are never placed (what VIbe does itself).
    #[serde(default)]
    skip: Vec<String>,
    /// Where each file goes. Without rules the layout is worked out.
    #[serde(default)]
    place: Vec<Place>,
    /// Where loose plugin files go: `plugins` or `mods`.
    #[serde(default)]
    target: Option<String>,
    /// More settings files (beside `SETTINGS`) to keep.
    #[serde(default)]
    keep: Vec<String>,
    /// Files other mods also ship (an ASI host): placed only when missing or
    /// listed in `replace`, and kept while another mod has them.
    #[serde(default)]
    shared: Vec<String>,
    #[serde(default)]
    replace: Vec<String>,
    /// Loaders (`vicehook`, ...) or store ids this mod cannot run beside.
    #[serde(default)]
    conflicts: Vec<String>,
    /// Files that show the mod is already there (placed by hand or by an
    /// older launcher): `plugins/name.asi`, `scripts/name.luau`, `mods/x.dll`.
    /// Default: those folders' files named after the id.
    #[serde(default)]
    detect: Vec<String>,
    /// The store category (`CATEGORIES`) a mod is listed in.
    #[serde(default)]
    category: String,
    /// Installed by its own setup or by hand: the store lists it and opens its
    /// page, and does not place its files.
    #[serde(default)]
    manual: bool,
    /// The mod publishes only pre-releases: the newest of them is used.
    #[serde(default)]
    prerelease: bool,
    /// Where the repository is: `github`, or another host the page is opened on.
    #[serde(default)]
    forge: String,
    /// The list's newest version, shown until the mod is installed.
    #[serde(default)]
    listed: Option<String>,
    #[serde(default)]
    listed_at: Option<String>,
}

/// One of VIbe's own projects, as its repository says.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Project {
    repo: String,
    summary: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Projects {
    schema: String,
    fetched: u64,
    projects: Vec<Project>,
}

/// The launcher's rules: the loaders, and by fingerprint how each mod is placed.
#[derive(Debug, Deserialize)]
struct Rules {
    schema: String,
    components: Vec<Entry>,
    mods: HashMap<String, Rule>,
    /// For VIbe's own projects, by the repository's name in lower case.
    own: HashMap<String, Rule>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
struct Rule {
    /// What a project of VIbe's own is, where its repository does not say.
    summary: String,
    needs: Vec<String>,
    assets: Vec<String>,
    root: Option<String>,
    skip: Vec<String>,
    place: Vec<Place>,
    target: Option<String>,
    keep: Vec<String>,
    shared: Vec<String>,
    replace: Vec<String>,
    /// Loaders, or the fingerprints of other mods.
    conflicts: Vec<String>,
    manual: bool,
    prerelease: bool,
}

/// What the store keeps of a mod in the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Listed {
    id: String,
    name: String,
    author: String,
    repo: String,
    forge: String,
    category: String,
    summary: String,
    version: Option<String>,
    at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct List {
    schema: String,
    fetched: u64,
    mods: Vec<Listed>,
}

#[derive(Debug, Clone, Deserialize)]
struct Place {
    from: String,
    to: String,
    /// A new name for the file (`dxgi.dll` placed as `mods/Menu.dll`).
    #[serde(default, rename = "as")]
    rename: Option<String>,
}

/// The fingerprint of a listed mod: its id and its repository.
fn key_of(id: &str, forge: &str, repo: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{id}\n{forge}\n{}", repo.to_ascii_lowercase())))
}

/// Text from the list as one plain line of at most `max` characters.
fn line(value: &serde_json::Value, max: usize) -> String {
    let text = value.as_str().unwrap_or_default();
    let clean: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
        .collect();
    let clean = clean.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if clean.chars().count() > max {
        clean.chars().take(max - 1).chain(['…']).collect()
    } else {
        clean
    }
}

/// The page of a repository, on the hosts the list links to.
fn page_of(forge: &str, repo: &str) -> Option<String> {
    let host = match forge {
        "" | "github" => "github.com",
        "gitlab" => "gitlab.com",
        "codeberg" => "codeberg.org",
        "codefloe" => "codefloe.com",
        _ => return None,
    };
    valid_repo(repo).then(|| format!("https://{host}/{repo}"))
}

/// The mods of the list that have a rule. Whatever else the list holds is
/// left out here and never kept.
fn read_list(value: &serde_json::Value, rules: &Rules) -> Result<Vec<Listed>> {
    let mut seen = std::collections::HashSet::new();
    let mods = value["mods"].as_array().context("The mod list has an unknown format")?;
    Ok(mods
        .iter()
        .filter_map(|m| {
            let (id, repo) = (m["id"].as_str()?, m["repo"].as_str()?);
            // The list names the host only when it is not GitHub.
            let forge = m["forge"].as_str().unwrap_or("github");
            let category = m["category"].as_str()?;
            if !rules.mods.contains_key(&key_of(id, forge, repo))
                || m["hidden"] == true
                || !valid_id(id)
                || page_of(forge, repo).is_none()
                || !CATEGORIES.contains(&category)
                || !seen.insert(id.to_owned())
            {
                return None;
            }
            let page = &m["gh"];
            let name = line(&m["name"], 80);
            let summary = ["description", "lead"].iter().map(|k| line(&page[*k], 300)).find(|s| !s.is_empty());
            Some(Listed {
                id: id.to_owned(),
                name: if name.is_empty() { id.to_owned() } else { name },
                author: repo.split('/').next()?.to_owned(),
                repo: repo.to_owned(),
                forge: forge.to_owned(),
                category: category.to_owned(),
                summary: summary.unwrap_or_default(),
                version: Some(line(&page["release"]["tag"], 60)).filter(|v| !v.is_empty()),
                at: Some(line(&page["release"]["at"], 40)).filter(|v| !v.is_empty()),
            })
        })
        .collect())
}

/// VIbe's own projects among the repositories of [`OWNER`]'s page.
fn read_projects(value: &serde_json::Value) -> Result<Vec<Project>> {
    let all = value.as_array().context("GitHub's list of VIbe's projects has an unknown format")?;
    let mut projects: Vec<Project> = all
        .iter()
        .filter(|r| r["fork"] != true && r["private"] != true && r["archived"] != true)
        .filter_map(|r| {
            let repo = r["full_name"].as_str().filter(|repo| valid_repo(repo))?;
            let (owner, name) = repo.split_once('/')?;
            (owner.eq_ignore_ascii_case(OWNER) && !THIS.iter().any(|own| name.eq_ignore_ascii_case(own)) && !name.starts_with('.'))
                .then(|| Project { repo: repo.to_owned(), summary: line(&r["description"], 300) })
        })
        .collect();
    projects.sort_by_key(|p| p.repo.to_ascii_lowercase());
    projects.dedup_by_key(|p| own_id(&p.repo));
    Ok(projects)
}

/// A project's id in the store: its repository's name.
fn own_id(repo: &str) -> String {
    let name = repo.rsplit('/').next().unwrap_or(repo).to_ascii_lowercase();
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(64).collect()
}

fn projects_path(base: &Path) -> PathBuf {
    base.join("mod-store").join("own-projects.json")
}

fn kept_projects(base: &Path) -> Option<Projects> {
    fs::read(projects_path(base))
        .ok()
        .and_then(|b| serde_json::from_slice::<Projects>(&b).ok())
        .filter(|p| p.schema == OWN_SCHEMA && p.projects.iter().all(|p| valid_repo(&p.repo)))
}

/// As [`update_list`], for VIbe's own projects.
fn update_projects(base: &Path, refresh: bool) -> Result<()> {
    if !refresh && kept_projects(base).is_some_and(|p| now().saturating_sub(p.fetched) < LIST_FRESH_SECS) {
        return Ok(());
    }
    let url = format!("https://api.github.com/users/{OWNER}/repos?per_page=100");
    let projects = read_projects(&json(get_newer(&client(Duration::from_secs(30))?, &url, None)?)?)?;
    let path = projects_path(base);
    fs::create_dir_all(path.parent().unwrap())?;
    write_atomic(&path, &serde_json::to_vec_pretty(&Projects { schema: OWN_SCHEMA.into(), fetched: now(), projects })?)
}

fn list_path(base: &Path) -> PathBuf {
    base.join("mod-store").join("list.json")
}

fn kept_list(base: &Path) -> Option<List> {
    fs::read(list_path(base))
        .ok()
        .and_then(|b| serde_json::from_slice::<List>(&b).ok())
        .filter(|l| l.schema == LIST_SCHEMA)
}

fn fetch_list() -> Result<serde_json::Value> {
    let response = Client::builder()
        .user_agent(concat!("VIbe-launcher/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .and_then(|c| c.get(LIST_URL).send())
        .context("Reaching the mod list")?;
    ensure!(response.status().is_success(), "The mod list answered {}", response.status());
    let mut bytes = Vec::new();
    response.take(MAX_LIST + 1).read_to_end(&mut bytes).context("Reading the mod list")?;
    ensure!(bytes.len() as u64 <= MAX_LIST, "The mod list is too large");
    serde_json::from_slice(&bytes).context("Reading the mod list")
}

/// Reads the list again when it is due (or `refresh`). A list that cannot be
/// read leaves the one kept from before in use.
fn update_list(base: &Path, refresh: bool) -> Result<()> {
    if !refresh && kept_list(base).is_some_and(|l| now().saturating_sub(l.fetched) < LIST_FRESH_SECS) {
        return Ok(());
    }
    let mods = read_list(&fetch_list()?, &rules()?)?;
    let path = list_path(base);
    fs::create_dir_all(path.parent().unwrap())?;
    write_atomic(&path, &serde_json::to_vec_pretty(&List { schema: LIST_SCHEMA.into(), fetched: now(), mods })?)
}

fn rules() -> Result<Rules> {
    let rules: Rules = serde_json::from_str(RULES).context("Reading the store's rules")?;
    ensure!(rules.schema == RULES_SCHEMA, "The store's rules are not a {RULES_SCHEMA} file");
    Ok(rules)
}

/// The kept list and the rules put together.
fn listed_mods(rules: &Rules, list: &[Listed]) -> Vec<Entry> {
    let ids: HashMap<String, &str> =
        list.iter().map(|m| (key_of(&m.id, &m.forge, &m.repo), m.id.as_str())).collect();
    list.iter()
        .filter_map(|m| {
            let rule = rules.mods.get(&key_of(&m.id, &m.forge, &m.repo))?.clone();
            Some(Entry {
                id: m.id.clone(),
                name: m.name.clone(),
                author: m.author.clone(),
                repo: m.repo.clone(),
                summary: m.summary.clone(),
                needs: rule.needs,
                provides: None,
                branch: None,
                assets: rule.assets,
                root: rule.root,
                skip: rule.skip,
                place: rule.place,
                target: rule.target,
                keep: rule.keep,
                shared: rule.shared,
                replace: rule.replace,
                conflicts: rule
                    .conflicts
                    .into_iter()
                    .filter_map(|c| if c.len() == 64 { ids.get(&c).map(|id| (*id).to_owned()) } else { Some(c) })
                    .collect(),
                detect: Vec::new(),
                category: m.category.clone(),
                // Only GitHub's releases are downloaded.
                manual: rule.manual || m.forge != "github",
                prerelease: rule.prerelease,
                forge: m.forge.clone(),
                listed: m.version.clone(),
                listed_at: m.at.clone(),
            })
        })
        .collect()
}

/// VIbe's own projects as entries of the store. One without a rule is shown and its page opened.
fn own_entries(rules: &Rules, projects: &[Project]) -> Vec<Entry> {
    projects
        .iter()
        .map(|p| {
            let id = own_id(&p.repo);
            let name = p.repo.rsplit('/').next().unwrap_or(&p.repo).replace(['-', '_'], " ");
            let rule = rules.own.get(&id).cloned().unwrap_or_else(|| Rule { manual: true, ..Rule::default() });
            Entry {
                name,
                author: OWNER.to_owned(),
                repo: p.repo.clone(),
                summary: if p.summary.is_empty() { rule.summary } else { p.summary.clone() },
                needs: rule.needs,
                assets: rule.assets,
                root: rule.root,
                skip: rule.skip,
                place: rule.place,
                target: rule.target,
                keep: rule.keep,
                shared: rule.shared,
                replace: rule.replace,
                conflicts: rule.conflicts,
                category: OWN.to_owned(),
                manual: rule.manual,
                prerelease: rule.prerelease,
                provides: None,
                branch: None,
                detect: Vec::new(),
                forge: "github".to_owned(),
                listed: None,
                listed_at: None,
                id,
            }
        })
        .collect()
}

fn valid_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |s: Option<&str>| {
        s.is_some_and(|s| {
            !s.is_empty()
                && !s.starts_with('.')
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

fn valid_branch(branch: &str) -> bool {
    !branch.is_empty()
        && !branch.contains("..")
        && !branch.starts_with(['/', '-'])
        && branch
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn catalog_path(base: &Path) -> PathBuf {
    base.join("mod-store").join("catalog.json")
}

fn parse_catalog(text: &str, what: &str) -> Result<Catalog> {
    let catalog: Catalog =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| format!("Reading {what}"))?;
    ensure!(catalog.schema == CATALOG_SCHEMA, "{what} is not a {CATALOG_SCHEMA} file");
    Ok(catalog)
}

/// The user's own catalog, if there is one.
fn user_catalog(base: &Path) -> Result<Option<Catalog>> {
    let path = catalog_path(base);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("Reading {}", path.display())),
    };
    let text = std::str::from_utf8(&bytes).context("The store catalog is not UTF-8")?;
    parse_catalog(text, &path.display().to_string()).map(Some)
}

fn check_catalog(catalog: &Catalog) -> Result<()> {
    let mut seen = HashMap::new();
    for entry in catalog.components.iter().chain(&catalog.mods) {
        ensure!(valid_id(&entry.id), "Invalid store id: {}", entry.id);
        ensure!(
            seen.insert(entry.id.clone(), ()).is_none(),
            "The store lists {} twice",
            entry.id
        );
        ensure!(valid_repo(&entry.repo), "Invalid repository for {}", entry.id);
        if let Some(branch) = &entry.branch {
            ensure!(valid_branch(branch), "Invalid branch for {}", entry.id);
        }
        for need in &entry.needs {
            ensure!(
                // (One of VIbe's own may need another, whether or not that one is listed now.)
                entry.category == OWN
                    || catalog
                        .components
                        .iter()
                        .any(|c| c.provides.as_deref() == Some(need)),
                "{} needs {need}, which the store does not list",
                entry.id
            );
        }
        for rule in &entry.place {
            root_of(&rule.to)?;
            if let Some(name) = &rule.rename {
                ensure!(mods::safe_name(name), "Invalid new name for {}", entry.id);
            }
        }
    }
    for entry in &catalog.mods {
        ensure!(
            entry.category == OWN || CATEGORIES.contains(&entry.category.as_str()),
            "{} is in no store category",
            entry.id
        );
    }
    Ok(())
}

/// The loaders and the listed mods, with those of the user's own catalog that
/// the list does not have (in the category they name, else Other). For a mod
/// both have, the list's is used.
fn load_catalog(base: &Path) -> Result<Catalog> {
    let rules = rules()?;
    let mods = listed_mods(&rules, &kept_list(base).map(|l| l.mods).unwrap_or_default());
    // (A project of VIbe's own that the list has too is in VIbe's tab alone.)
    let mut own = own_entries(&rules, &kept_projects(base).map(|p| p.projects).unwrap_or_default());
    let mine = |repo: &str| repo.split('/').next().is_some_and(|owner| owner.eq_ignore_ascii_case(OWNER));
    own.extend(mods.into_iter().filter(|m| own.iter().all(|o| o.id != m.id) && !(m.forge == "github" && mine(&m.repo))).collect::<Vec<_>>());
    let mut catalog = Catalog { schema: CATALOG_SCHEMA.into(), components: rules.components, mods: own };
    if let Some(own) = user_catalog(base)? {
        let known = |c: &Catalog, id: &str| c.components.iter().chain(&c.mods).any(|e| e.id == id);
        for entry in own.components {
            if !known(&catalog, &entry.id) {
                catalog.components.push(entry);
            }
        }
        for mut entry in own.mods {
            if !known(&catalog, &entry.id) {
                if !CATEGORIES.contains(&entry.category.as_str()) {
                    entry.category = DEFAULT_CATEGORY.to_owned();
                }
                catalog.mods.push(entry);
            }
        }
    }
    check_catalog(&catalog)?;
    Ok(catalog)
}

impl Catalog {
    fn all(&self) -> impl Iterator<Item = &Entry> {
        self.components.iter().chain(&self.mods)
    }

    fn find(&self, id: &str) -> Result<&Entry> {
        self.components
            .iter()
            .chain(&self.mods)
            .find(|e| e.id == id)
            .context("The store no longer lists this mod. Refresh the store.")
    }
}

// ---------------------------------------------------------------------------
// GitHub
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    version: String,
    #[serde(default)]
    published: String,
    #[serde(default)]
    notes: String,
    assets: Vec<Asset>,
    #[serde(default)]
    etag: Option<String>,
    #[serde(default)]
    fetched: u64,
    /// What the lookup was for (a branch, or releases), so a catalog change
    /// is not answered from the old lookup.
    #[serde(default)]
    key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Asset {
    name: String,
    url: String,
    #[serde(default)]
    size: u64,
}

/// What [`get_newer`] says of a repository without a release.
const NO_RELEASE: &str = "no such release";

impl Release {
    /// Kept for a project that has no release: no version.
    fn none(entry: &Entry) -> Self {
        Self {
            version: String::new(),
            published: String::new(),
            notes: String::new(),
            assets: Vec::new(),
            etag: None,
            fetched: now(),
            key: lookup_key(entry),
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn json(response: Response) -> Result<serde_json::Value> {
    let status = response.status();
    ensure!(status.is_success(), "GitHub answered {status}");
    let mut bytes = Vec::new();
    response
        .take(8 << 20)
        .read_to_end(&mut bytes)
        .context("Reading GitHub's answer")?;
    serde_json::from_slice(&bytes).context("Reading GitHub's answer")
}

fn excerpt(text: &str) -> String {
    let text = text.trim();
    let mut out: String = text.chars().take(600).collect();
    if out.len() < text.len() {
        out.push('…');
    }
    out
}

fn lookup_key(entry: &Entry) -> String {
    match &entry.branch {
        Some(branch) => format!("{}@{branch}", entry.repo),
        None if entry.prerelease => format!("{}@prereleases", entry.repo),
        None => format!("{}@releases", entry.repo),
    }
}

fn fetch_release(client: &Client, entry: &Entry, cached: Option<&Release>) -> Result<Release> {
    let key = lookup_key(entry);
    let cached = cached.filter(|c| c.key == key);
    let etag = cached.and_then(|c| c.etag.as_deref());
    let url = match &entry.branch {
        Some(branch) => format!("https://api.github.com/repos/{}/commits/{branch}", entry.repo),
        None if entry.prerelease => format!("https://api.github.com/repos/{}/releases?per_page=5", entry.repo),
        None => format!("https://api.github.com/repos/{}/releases/latest", entry.repo),
    };
    let response = get_newer(client, &url, etag)?;
    if response.status() == StatusCode::NOT_MODIFIED
        && let Some(cached) = cached
    {
        let mut release = cached.clone();
        release.fetched = now();
        return Ok(release);
    }
    let etag = response
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut value = json(response)?;
    if entry.branch.is_none() && entry.prerelease {
        value = value
            .as_array()
            .and_then(|all| all.iter().find(|r| r["draft"] != true))
            .cloned()
            .context("GitHub has no such release or repository")?;
    }
    let release = if let Some(branch) = &entry.branch {
        let sha = value["sha"].as_str().context("GitHub gave no commit")?;
        ensure!(
            sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
            "GitHub gave an invalid commit"
        );
        let name = entry.repo.rsplit('/').next().unwrap_or("mod");
        Release {
            version: sha[..7].to_owned(),
            published: value["commit"]["committer"]["date"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            notes: excerpt(value["commit"]["message"].as_str().unwrap_or_default()),
            assets: vec![Asset {
                name: format!("{name}-{branch}.zip").replace('/', "-"),
                url: format!("https://codeload.github.com/{}/zip/{sha}", entry.repo),
                size: 0,
            }],
            etag,
            fetched: now(),
            key,
        }
    } else {
        let assets = value["assets"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|a| {
                        Some(Asset {
                            name: a["name"].as_str()?.to_owned(),
                            url: a["browser_download_url"].as_str()?.to_owned(),
                            size: a["size"].as_u64().unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Release {
            version: value["tag_name"]
                .as_str()
                .context("GitHub gave no release tag")?
                .to_owned(),
            published: value["published_at"].as_str().unwrap_or_default().to_owned(),
            notes: excerpt(value["body"].as_str().unwrap_or_default()),
            assets,
            etag,
            fetched: now(),
            key,
        }
    };
    Ok(release)
}

fn cache_path(base: &Path) -> PathBuf {
    base.join("mod-store").join("releases.json")
}

fn load_cache(base: &Path) -> HashMap<String, Release> {
    fs::read(cache_path(base))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_cache(base: &Path, cache: &HashMap<String, Release>) -> Result<()> {
    let path = cache_path(base);
    fs::create_dir_all(path.parent().unwrap())?;
    write_atomic(&path, &serde_json::to_vec_pretty(cache)?)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("Missing folder")?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path)
        .map_err(|e| e.error)
        .with_context(|| format!("Saving {}", path.display()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// What is installed
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
struct Manifest {
    schema: String,
    #[serde(default)]
    items: BTreeMap<String, Installed>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Installed {
    name: String,
    version: String,
    installed: u64,
    files: Vec<Record>,
    /// Found already in place rather than installed by the store.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    adopted: bool,
}

/// One file, relative to VIbe.exe's folder (`/`-separated). `sha256` is what
/// the store wrote; none for a file it found there and left alone.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    path: String,
    #[serde(default)]
    sha256: Option<String>,
}

fn load_manifest(runner: &Path) -> Result<Manifest> {
    let path = runner.join(MANIFEST);
    let Some(meta) = mods::metadata(&path)? else {
        return Ok(Manifest {
            schema: MANIFEST_SCHEMA.into(),
            items: BTreeMap::new(),
        });
    };
    ensure!(meta.is_file() && meta.len() < 16 << 20, "Invalid {MANIFEST}");
    let manifest: Manifest = serde_json::from_slice(&fs::read(&path)?)
        .with_context(|| format!("Reading {}", path.display()))?;
    ensure!(
        manifest.schema == MANIFEST_SCHEMA,
        "Unexpected format in {MANIFEST}"
    );
    Ok(manifest)
}

/// Which installed mod each file is of, by its path in small letters.
pub(crate) fn owners(runner: &Path) -> HashMap<String, String> {
    let items = load_manifest(runner).map(|m| m.items).unwrap_or_default();
    items.into_values().flat_map(|i| { let name = i.name; i.files.into_iter().map(move |f| (lower(&f.path), name.clone())) }).collect()
}

fn save_manifest(runner: &Path, manifest: &Manifest) -> Result<()> {
    write_atomic(&runner.join(MANIFEST), &serde_json::to_vec_pretty(manifest)?)
}

// ---------------------------------------------------------------------------
// The store's view
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreView {
    pub catalog: PathBuf,
    pub found: bool,
    pub ready: bool,
    pub components: Vec<ItemView>,
    /// Every listed mod. GitHub was asked only about those installed; the
    /// others show the list's newest version.
    pub mods: Vec<ItemView>,
    pub categories: Vec<String>,
    /// When the list was read (seconds since 1970), if it ever was.
    pub listed: Option<u64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub id: String,
    pub name: String,
    pub author: String,
    pub summary: String,
    pub repo: String,
    pub needs: Vec<String>,
    pub provides: Option<String>,
    /// The version the store installed.
    pub installed: Option<String>,
    pub latest: Option<String>,
    pub published: Option<String>,
    pub notes: Option<String>,
    pub update: bool,
    /// A loader found beside VIbe.exe, however it got there.
    pub present: bool,
    /// Needs not met yet.
    pub missing: Vec<String>,
    /// What is installed that this mod cannot run beside.
    pub conflicts: Vec<String>,
    pub category: String,
    /// Installed from its own page, not by the store.
    pub manual: bool,
    /// A project of VIbe's own without a release yet.
    pub unreleased: bool,
    /// Installed by the store, but no longer in the list: it can be removed.
    pub gone: bool,
}

fn present(config: &Config, provides: &str) -> bool {
    match provides {
        "vise" => mods::vise_root(config).ok().flatten().is_some(),
        "vicehook" => mods::runner(config).is_ok_and(|dir| {
            fs::read_dir(dir.join("mods")).is_ok_and(|list| {
                list.flatten().any(|e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|n| n.eq_ignore_ascii_case(mods::ASI_HOST))
                })
            })
        }),
        _ => false,
    }
}

/// Whether a need is met: the loader is there, or the store put the mod in.
fn met(config: &Config, manifest: &Manifest, need: &str) -> bool {
    present(config, need) || manifest.items.contains_key(need)
}

/// What a need is called.
fn need_name<'a>(catalog: &'a Catalog, need: &'a str) -> &'a str {
    catalog
        .components
        .iter()
        .find(|c| c.provides.as_deref() == Some(need))
        .or_else(|| catalog.mods.iter().find(|m| m.id == need))
        .map_or(need, |c| c.name.as_str())
}

/// The installed mods that need `entry`.
fn users_of<'a>(catalog: &'a Catalog, manifest: &Manifest, entry: &Entry) -> Vec<&'a str> {
    let is_it = |need: &String| *need == entry.id || Some(need) == entry.provides.as_ref();
    catalog
        .mods
        .iter()
        .filter(|m| manifest.items.contains_key(&m.id) && m.needs.iter().any(is_it))
        .map(|m| m.name.as_str())
        .collect()
}

/// The names of what is installed that `entry` cannot run beside: a loader
/// it lists (found however it got there) or another store mod.
fn conflicting(catalog: &Catalog, entry: &Entry, config: &Config, manifest: &Manifest) -> Vec<String> {
    let name = |id: &str| catalog.find(id).map_or(id.to_owned(), |e| e.name.clone());
    let mut found: Vec<String> = entry
        .conflicts
        .iter()
        .filter(|c| present(config, c) || manifest.items.contains_key(c.as_str()))
        .map(|c| {
            catalog
                .components
                .iter()
                .find(|e| e.provides.as_deref() == Some(c.as_str()))
                .map_or_else(|| name(c), |e| e.name.clone())
        })
        .collect();
    // Conflicts go both ways: an installed mod that lists this one.
    for other in catalog.components.iter().chain(&catalog.mods) {
        if other.id != entry.id
            && manifest.items.contains_key(&other.id)
            && (other.conflicts.contains(&entry.id)
                || entry.provides.as_ref().is_some_and(|p| other.conflicts.contains(p)))
            && !found.contains(&other.name)
        {
            found.push(other.name.clone());
        }
    }
    found
}

/// Where a mod's own files would be if it is already there. Paths are
/// relative to VIbe.exe's folder, `/`-separated, as the manifest keeps them.
fn detected_files(entry: &Entry, roots: &Roots) -> Vec<String> {
    let guesses: Vec<String> = if entry.detect.is_empty() {
        let id = entry.id.as_str();
        let underscored = id.replace('-', "_");
        vec![
            format!("plugins/{id}.asi"),
            format!("plugins/{underscored}.asi"),
            format!("mods/{id}.asi"),
            format!("mods/{id}.dll"),
            format!("scripts/{id}.luau"),
            format!("scripts/{underscored}.luau"),
        ]
    } else {
        entry.detect.clone()
    };
    let mut found = Vec::new();
    for guess in guesses {
        let Some((first, rest)) = guess.split_once('/') else {
            continue;
        };
        let Ok((root, mut rel)) = root_of(first) else {
            continue;
        };
        let parts: Vec<String> = rest.split('/').map(str::to_owned).collect();
        if parts
            .iter()
            .any(|p| !mods::safe_name(p) || p == "." || p == "..")
        {
            continue;
        }
        rel.extend(parts);
        let path = rel.iter().fold(roots.dir(root), |p, part| p.join(part));
        if let Ok(Some(_)) = existing(&path) {
            let rel = rel_string(roots, &path);
            if !found.iter().any(|f: &String| f.eq_ignore_ascii_case(&rel)) {
                found.push(rel);
            }
        }
    }
    found
}

/// Takes in mods that are already in place but were not put there by the
/// store, as the release current when they are first seen. They then show
/// as installed, and a later release shows as an update that replaces them.
/// Their files are recorded without a hash: the store never deletes them on
/// its own, but an update overwrites them.
fn adopt_found(
    catalog: &Catalog,
    config: &Config,
    manifest: &mut Manifest,
    cache: &HashMap<String, Release>,
) -> Result<bool> {
    let Ok(roots) = Roots::new(config) else {
        return Ok(false);
    };
    let changed = adopt_into(catalog, &roots, manifest, cache);
    if changed {
        save_manifest(&roots.runner, manifest)?;
    }
    Ok(changed)
}

fn adopt_into(
    catalog: &Catalog,
    roots: &Roots,
    manifest: &mut Manifest,
    cache: &HashMap<String, Release>,
) -> bool {
    let owned: Vec<String> = manifest
        .items
        .values()
        .flat_map(|i| i.files.iter().map(|r| lower(&r.path)))
        .collect();
    let mut changed = false;
    for entry in &catalog.mods {
        if manifest.items.contains_key(&entry.id) {
            continue;
        }
        let Some(release) = cache.get(&entry.id).filter(|r| r.key == lookup_key(entry)) else {
            continue;
        };
        let files: Vec<String> = detected_files(entry, roots)
            .into_iter()
            .filter(|f| !owned.contains(&lower(f)))
            .collect();
        if files.is_empty() {
            continue;
        }
        manifest.items.insert(
            entry.id.clone(),
            Installed {
                name: entry.name.clone(),
                version: release.version.clone(),
                installed: now(),
                files: files
                    .into_iter()
                    .map(|path| Record { path, sha256: None })
                    .collect(),
                adopted: true,
            },
        );
        changed = true;
    }
    changed
}

/// The version without the `v` one side writes and the other does not.
fn bare(version: &str) -> &str {
    version.trim().trim_start_matches(['v', 'V'])
}

/// The store: the loaders and the listed mods. The list is read again when it
/// is due, and GitHub asked about the loaders and what is installed.
pub fn view(base: &Path, config: &Config, refresh: bool) -> Result<StoreView> {
    let catalog_file = catalog_path(base);
    let stale_list = update_list(base, refresh).err();
    let stale_projects = update_projects(base, refresh).err();
    let catalog = load_catalog(base)?;
    let mut warnings: Vec<String> = [stale_list, stale_projects].into_iter().flatten().map(|e| format!("{e:#}")).collect();
    let runner = mods::runner(config).ok();
    let mut manifest = match &runner {
        Some(dir) => load_manifest(dir).unwrap_or_else(|e| {
            warnings.push(format!("{e:#}"));
            Manifest::default()
        }),
        None => Manifest::default(),
    };
    let mut cache = load_cache(base);
    let roots = Roots::new(config).ok();
    let entries: Vec<&Entry> = catalog
        .all()
        .filter(|e| {
            e.provides.is_some()
                || e.category == OWN
                || manifest.items.contains_key(&e.id)
                || (!e.manual && roots.as_ref().is_some_and(|r| !detected_files(e, r).is_empty()))
        })
        .collect();
    let stale: Vec<&Entry> = entries
        .iter()
        .copied()
        .filter(|e| {
            refresh
                || cache
                    .get(&e.id)
                    .is_none_or(|c| c.key != lookup_key(e) || now().saturating_sub(c.fetched) > FRESH_SECS)
        })
        .collect();
    if !stale.is_empty() {
        let client = client(Duration::from_secs(30))?;
        let mut limited = false;
        for entry in stale {
            if limited {
                break;
            }
            match fetch_release(&client, entry, cache.get(&entry.id)) {
                Ok(release) => {
                    cache.insert(entry.id.clone(), release);
                }
                // A project of VIbe's own that has no release yet: not asked about again for a while.
                Err(e) if entry.category == OWN && format!("{e:#}").contains(NO_RELEASE) => {
                    cache.insert(entry.id.clone(), Release::none(entry));
                }
                Err(e) => {
                    let text = format!("{e:#}");
                    limited = text.contains("hourly limit");
                    warnings.push(format!("{}: {text}", entry.name));
                }
            }
        }
        if let Err(e) = save_cache(base, &cache) {
            warnings.push(format!("{e:#}"));
        }
    }
    if runner.is_some()
        && let Err(e) = adopt_found(&catalog, config, &mut manifest, &cache)
    {
        warnings.push(format!("{e:#}"));
    }
    let manifest = manifest;
    let item = |entry: &Entry| {
        let release = cache.get(&entry.id).filter(|r| r.key == lookup_key(entry) && !r.version.is_empty());
        let installed = manifest.items.get(&entry.id).map(|i| i.version.clone());
        let conflicts = if installed.is_some() {
            Vec::new()
        } else {
            conflicting(&catalog, entry, config, &manifest)
        };
        let missing = entry
            .needs
            .iter()
            .filter(|need| !met(config, &manifest, need))
            .cloned()
            .collect();
        ItemView {
            id: entry.id.clone(),
            name: entry.name.clone(),
            author: entry.author.clone(),
            summary: entry.summary.clone(),
            repo: entry.repo.clone(),
            needs: entry.needs.clone(),
            provides: entry.provides.clone(),
            update: matches!((&installed, release), (Some(have), Some(r)) if bare(have) != bare(&r.version)),
            installed,
            latest: release.map(|r| r.version.clone()).or_else(|| entry.listed.clone()),
            published: release
                .map(|r| r.published.clone())
                .or_else(|| entry.listed_at.clone())
                .filter(|s| !s.is_empty()),
            notes: release.map(|r| r.notes.clone()).filter(|s| !s.is_empty()),
            present: entry.provides.as_deref().is_some_and(|p| present(config, p)),
            missing,
            conflicts,
            category: entry.category.clone(),
            manual: entry.manual,
            unreleased: entry.category == OWN && release.is_none(),
            gone: false,
        }
    };
    let mut mods: Vec<ItemView> = catalog.mods.iter().map(item).collect();
    // What the store put in stays removable when the list no longer has it.
    for (id, have) in manifest.items.iter().filter(|(id, _)| catalog.find(id).is_err()) {
        mods.push(ItemView {
            id: id.clone(),
            name: have.name.clone(),
            author: String::new(),
            summary: String::new(),
            repo: String::new(),
            needs: Vec::new(),
            provides: None,
            installed: Some(have.version.clone()),
            latest: None,
            published: None,
            notes: None,
            update: false,
            present: false,
            missing: Vec::new(),
            conflicts: Vec::new(),
            category: String::new(),
            manual: true,
            unreleased: false,
            gone: true,
        });
    }
    Ok(StoreView {
        catalog: catalog_file,
        found: true,
        ready: runner.is_some(),
        components: catalog.components.iter().map(item).collect(),
        mods,
        categories: [OWN].iter().chain(CATEGORIES).map(|c| (*c).to_owned()).collect(),
        listed: kept_list(base).map(|l| l.fetched),
        warnings,
    })
}

pub fn page(base: &Path, id: &str) -> Result<String> {
    let catalog = load_catalog(base)?;
    let entry = catalog.find(id)?;
    page_of(&entry.forge, &entry.repo).context("This mod has no page the store can open")
}

// ---------------------------------------------------------------------------
// Where files go
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Root {
    Runner,
    Mods,
    Plugins,
    Scripts,
}

/// `plugins`, `mods/menu`, ... → the root and the folders under it.
fn root_of(to: &str) -> Result<(Root, Vec<String>)> {
    let mut parts = to.split('/').filter(|s| !s.is_empty());
    let root = match parts.next() {
        Some("runner") => Root::Runner,
        Some("mods") => Root::Mods,
        Some("plugins") => Root::Plugins,
        Some("scripts") => Root::Scripts,
        _ => bail!("Unknown store folder: {to}"),
    };
    let rest: Vec<String> = parts.map(str::to_owned).collect();
    for part in &rest {
        ensure!(
            mods::safe_name(part) && part != "." && part != "..",
            "Invalid store folder: {to}"
        );
    }
    Ok((root, rest))
}

struct Roots {
    runner: PathBuf,
    plugins: PathBuf,
    scripts: PathBuf,
}

impl Roots {
    fn new(config: &Config) -> Result<Self> {
        let runner = mods::runner(config)?;
        let (plugins, scripts) = match mods::vise_root(config)? {
            Some(dir) => {
                let settings = mods::vise_config(&dir)?;
                (settings.plugins, settings.scripts)
            }
            None => (runner.join("plugins"), runner.join("scripts")),
        };
        for dir in [&plugins, &scripts] {
            ensure!(
                dir.starts_with(&runner),
                "VISE's folders must be inside VIbe.exe's folder"
            );
        }
        Ok(Self {
            runner,
            plugins,
            scripts,
        })
    }

    fn dir(&self, root: Root) -> PathBuf {
        match root {
            Root::Runner => self.runner.clone(),
            Root::Mods => self.runner.join("mods"),
            Root::Plugins => self.plugins.clone(),
            Root::Scripts => self.scripts.clone(),
        }
    }
}

/// The folder VISE loads plugins from.
pub fn plugins_dir(config: &Config) -> Result<PathBuf> {
    Ok(Roots::new(config)?.plugins)
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// `*` and `?` within one name, `**` for any folders. No case.
fn glob(pattern: &str, path: &str) -> bool {
    fn name(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) => name(&p[1..], s) || (!s.is_empty() && name(p, &s[1..])),
            (Some(b'?'), Some(_)) => name(&p[1..], &s[1..]),
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && name(&p[1..], &s[1..]),
            _ => false,
        }
    }
    fn parts(p: &[&str], s: &[&str]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(&"**") => parts(&p[1..], s) || (!s.is_empty() && parts(p, &s[1..])),
            Some(first) => {
                !s.is_empty() && name(first.as_bytes(), s[0].as_bytes()) && parts(&p[1..], &s[1..])
            }
        }
    }
    let p: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let s: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    parts(&p, &s)
}

/// One file from a download and where it goes.
#[derive(Debug, Clone)]
struct Planned {
    source: Source,
    from: String,
    root: Root,
    rel: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
enum Source {
    Zip { asset: usize, index: usize },
    Loose { asset: usize },
}

/// Files in a download that are for people, installers or other systems.
fn skipped_top_file(name: &str) -> bool {
    let n = lower(name);
    [
        "readme", "license", "licence", "changelog", "credits", "notice", "install", "copying",
        "sha256sums", "checksums",
    ]
    .iter()
    .any(|p| n.starts_with(p))
        || [
            ".md", ".pdf", ".html", ".htm", ".url", ".bat", ".cmd", ".ps1", ".sh", ".exe", ".sha256",
            ".sig", ".png", ".jpg", ".jpeg", ".gif", ".webp",
        ]
        .iter()
        .any(|ext| n.ends_with(ext))
}

fn skipped_top_dir(name: &str) -> bool {
    matches!(
        lower(name).as_str(),
        "docs"
            | "doc"
            | "source"
            | "src"
            | "sdk"
            | "include"
            | "assets"
            | "screenshots"
            | "images"
            | ".github"
            | "linux"
            | "mac"
            | "macos"
            | "tools"
            | "build"
    )
}

fn junk(path: &str) -> bool {
    path.split('/').any(|p| {
        let p = lower(p);
        p == "__macosx" || p == ".ds_store" || p == "thumbs.db" || p == "desktop.ini" || p == ".git"
    })
}

/// Works out where each file of a download goes. `paths` are the download's
/// files (`/`-separated); the answer pairs each placed file with its folder.
/// What a mod says of its own settings, for Tools > Mod Settings.
fn describes_settings(parts: &[String]) -> bool {
    parts.len() == 2 && parts[0].eq_ignore_ascii_case(crate::mod_settings::FOLDER) && glob("*.json", &parts[1])
}

fn layout(entry: &Entry, paths: &[String]) -> Result<Vec<(usize, Root, Vec<String>)>> {
    let mut files: Vec<(usize, Vec<String>)> = paths
        .iter()
        .enumerate()
        .filter(|(_, p)| !junk(p))
        .map(|(i, p)| (i, p.split('/').filter(|s| !s.is_empty()).map(str::to_owned).collect()))
        .collect();
    if let Some(marker) = &entry.root {
        let at = files
            .iter()
            .find(|(_, parts)| parts.last().is_some_and(|n| n.eq_ignore_ascii_case(marker)))
            .map(|(_, parts)| parts[..parts.len() - 1].to_vec())
            .with_context(|| format!("The download has no {marker}"))?;
        files.retain(|(_, parts)| parts.len() > at.len() && parts[..at.len()] == at[..]);
        for (_, parts) in &mut files {
            parts.drain(..at.len());
        }
    } else {
        // Strip folders that hold everything (`Mod-1.2/`), but not the ones
        // that say where files go.
        for _ in 0..3 {
            let Some(first) = files.first().and_then(|(_, p)| (p.len() > 1).then(|| p[0].clone()))
            else {
                break;
            };
            let keep = matches!(lower(&first).as_str(), "bin" | "plugins" | "scripts" | "mods");
            if keep || !files.iter().all(|(_, p)| p.len() > 1 && p[0] == first) {
                break;
            }
            for (_, parts) in &mut files {
                parts.remove(0);
            }
        }
    }
    files.retain(|(_, parts)| !entry.skip.iter().any(|s| glob(s, &parts.join("/"))));
    let mut out = Vec::new();
    if !entry.place.is_empty() {
        for (index, parts) in &files {
            let path = parts.join("/");
            let Some(rule) = entry.place.iter().find(|r| glob(&r.from, &path)) else {
                if describes_settings(parts) {
                    out.push((*index, Root::Runner, parts.clone()));
                }
                continue;
            };
            let (root, mut rel) = root_of(&rule.to)?;
            let pattern: Vec<&str> = rule.from.split('/').filter(|s| !s.is_empty()).collect();
            if pattern.last() == Some(&"**") && !pattern[..pattern.len() - 1].contains(&"**") {
                rel.extend(parts[pattern.len() - 1..].iter().cloned());
            } else {
                rel.push(rule.rename.clone().unwrap_or_else(|| parts.last().cloned().unwrap_or_default()));
            }
            out.push((*index, root, rel));
        }
        return Ok(out);
    }
    let has = |dir: &str| files.iter().any(|(_, p)| p.len() > 1 && p[0].eq_ignore_ascii_case(dir));
    let fallback = match entry.target.as_deref() {
        Some("mods") => Root::Mods,
        Some("plugins") => Root::Plugins,
        Some(other) => bail!("Unknown target {other} for {}", entry.id),
        None if entry.needs.iter().any(|n| n == "vise") => Root::Plugins,
        None => Root::Mods,
    };
    // A folder laid out like VIbe.exe's (`bin/plugins/...`), a `mods` folder,
    // or VISE's `plugins` and `scripts`: those say where their files go.
    let (base, bin) = if has("bin") {
        (1, true)
    } else {
        (0, false)
    };
    let mods_only = !bin && has("mods");
    let vise_dirs = bin || has("plugins") || has("scripts");
    for (index, parts) in &files {
        if bin && !parts[0].eq_ignore_ascii_case("bin") {
            continue;
        }
        let parts = &parts[base..];
        let Some(first) = parts.first() else { continue };
        let top = parts.len() == 1;
        let to = match lower(first).as_str() {
            crate::mod_settings::FOLDER => describes_settings(parts).then_some((Root::Runner, parts)),
            "plugins" if !top && (vise_dirs || bin) => Some((Root::Plugins, &parts[1..])),
            "scripts" if !top && (vise_dirs || bin) => Some((Root::Scripts, &parts[1..])),
            "mods" if !top && (mods_only || bin) => Some((Root::Mods, &parts[1..])),
            _ if mods_only => None,
            _ if vise_dirs => {
                // Beside the VISE folders, only loose settings go to VIbe.exe's folder.
                (top && glob("*.ini", first)).then_some((Root::Runner, parts))
            }
            _ if top && skipped_top_file(first) => None,
            _ if !top && skipped_top_dir(first) => None,
            _ if top && glob("*.luau", first) => Some((Root::Scripts, parts)),
            _ => Some((fallback, parts)),
        };
        if let Some((root, rel)) = to {
            out.push((*index, root, rel.to_vec()));
        }
    }
    Ok(out)
}

fn is_setting(entry: &Entry, name: &str) -> bool {
    SETTINGS
        .iter()
        .map(|s| s.to_string())
        .chain(entry.keep.iter().cloned())
        .any(|p| glob(&p, name))
}

fn listed(list: &[String], name: &str) -> bool {
    list.iter().any(|n| n.eq_ignore_ascii_case(name))
}

fn shared(entry: &Entry, name: &str) -> bool {
    listed(&entry.shared, name) || name.eq_ignore_ascii_case(mods::ASI_HOST)
}

/// Check a destination: inside VIbe.exe's folder, plain names, no runtime
/// files where the layer loads them, nothing that is a link.
fn check_target(entry: &Entry, roots: &Roots, root: Root, rel: &[String]) -> Result<PathBuf> {
    ensure!(!rel.is_empty(), "Empty file name in the download");
    for part in rel {
        ensure!(
            mods::safe_name(part) && part != "." && part != "..",
            "Unsafe file name in the download: {}",
            rel.join("/")
        );
    }
    let name = rel.last().unwrap();
    let base = roots.dir(root);
    let path = rel.iter().fold(base.clone(), |p, part| p.join(part));
    let parent = path.parent().unwrap();
    // Where the layer or Windows loads every DLL: VIbe.exe's folder and the mods root.
    let loads_all = parent == roots.runner || parent == roots.runner.join("mods");
    let vise_core = entry.provides.as_deref() == Some("vise")
        && parent == roots.runner
        && (name.eq_ignore_ascii_case("vise_core.dll") || name.eq_ignore_ascii_case("xinput1_4.dll"));
    if loads_all && !vise_core {
        ensure!(
            !mods::runtime_file(name),
            "{} would replace or add a runtime file ({name}); the store refuses it",
            entry.name
        );
    }
    let first = path
        .strip_prefix(&roots.runner)
        .ok()
        .and_then(|p| p.components().next())
        .and_then(|c| c.as_os_str().to_str())
        .context("A file would leave VIbe.exe's folder")?;
    ensure!(
        !mods::runtime_folder(first) && !first.eq_ignore_ascii_case(STAGING),
        "{} would write into VIbe's {first} folder; the store refuses it",
        entry.name
    );
    ensure!(
        !lower(name).ends_with(".disabled") && !lower(name).ends_with(".off"),
        "Unexpected parked file in the download: {name}"
    );
    // Every folder on the way must be a real folder (or not there yet).
    let mut dir = parent.to_owned();
    while !mods::check_dir(&dir)? {
        dir = dir.parent().context("Missing folder")?.to_owned();
    }
    if let Some(meta) = mods::metadata(&path)? {
        ensure!(meta.is_file(), "{} is a folder", path.display());
    }
    Ok(path)
}

/// The places a placed file can be after the user switched it off in the
/// Installed tab: `name.disabled`, `name.off`, or VISE's `.disabled` folder.
fn forms(path: &Path) -> [PathBuf; 4] {
    let name = path.file_name().unwrap().to_string_lossy();
    let dir = path.parent().unwrap();
    [
        path.to_owned(),
        dir.join(format!("{name}.disabled")),
        dir.join(format!("{name}.off")),
        dir.join(".disabled").join(&*name),
    ]
}

fn existing(path: &Path) -> Result<Option<PathBuf>> {
    for form in forms(path) {
        if let Some(meta) = mods::metadata(&form)? {
            ensure!(meta.is_file(), "{} is a folder", form.display());
            return Ok(Some(form));
        }
    }
    Ok(None)
}

fn hash_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("Reading {}", path.display()))?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn rel_string(roots: &Roots, path: &Path) -> String {
    path.strip_prefix(&roots.runner)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn progress(app: &AppHandle, id: &str, stage: &str, bytes: u64, total: u64) {
    let _ = app.emit(
        "store-progress",
        serde_json::json!({ "id": id, "stage": stage, "bytes": bytes, "total": total }),
    );
}

fn choose_assets<'a>(entry: &Entry, release: &'a Release) -> Result<Vec<(usize, &'a Asset)>> {
    if entry.branch.is_some() {
        return Ok(release.assets.iter().enumerate().collect());
    }
    let unwanted = |name: &str| {
        let n = lower(name);
        n.ends_with(".sha256")
            || n.ends_with(".sig")
            || n.ends_with(".pdb")
            || n.starts_with("sha256sums")
            || n.contains("source")
            || n.contains("-src")
            || n.contains("linux")
            || n.ends_with(".tar.gz")
    };
    let picked: Vec<(usize, &Asset)> = if entry.assets.is_empty() {
        let zips: Vec<_> = release
            .assets
            .iter()
            .enumerate()
            .filter(|(_, a)| glob("*.zip", &a.name) && !unwanted(&a.name))
            .collect();
        if zips.is_empty() {
            release
                .assets
                .iter()
                .enumerate()
                .filter(|(_, a)| ["*.asi", "*.dll", "*.luau"].iter().any(|p| glob(p, &a.name)))
                .collect()
        } else {
            zips.into_iter().take(1).collect()
        }
    } else {
        // The first pattern that matches wins, so a list can name a
        // preferred download and then a fallback.
        entry
            .assets
            .iter()
            .map(|p| {
                release
                    .assets
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| glob(p, &a.name) && !unwanted(&a.name))
                    .collect::<Vec<_>>()
            })
            .find(|found| !found.is_empty())
            .unwrap_or_default()
    };
    ensure!(
        !picked.is_empty(),
        "{} {} has no download the store can use",
        entry.name,
        release.version
    );
    Ok(picked)
}

fn fetch_asset(
    app: &AppHandle,
    client: &Client,
    entry: &Entry,
    asset: &Asset,
    into: &Path,
) -> Result<File> {
    ensure!(asset.size <= MAX_ASSET, "{} is too large", asset.name);
    let mut response = get_newer(client, &asset.url, None)?;
    ensure!(
        response.status().is_success(),
        "GitHub answered {} for {}",
        response.status(),
        asset.name
    );
    let total = response.content_length().unwrap_or(asset.size);
    let mut file = tempfile::tempfile_in(into).context("Preparing the download")?;
    let mut buffer = vec![0; 1 << 16];
    let mut done = 0_u64;
    loop {
        let read = response.read(&mut buffer).context("Downloading")?;
        if read == 0 {
            break;
        }
        done += read as u64;
        ensure!(done <= MAX_ASSET, "{} is too large", asset.name);
        file.write_all(&buffer[..read])?;
        progress(app, &entry.id, "download", done, total);
    }
    file.rewind()?;
    Ok(file)
}

struct Download {
    zips: HashMap<usize, zip::ZipArchive<File>>,
    loose: HashMap<usize, File>,
}

fn is_symlink(file: &zip::read::ZipFile<'_, File>) -> bool {
    file.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
}

impl Download {
    /// Every file in the download, `/`-separated, and where it comes from.
    fn files(&mut self, names: &HashMap<usize, String>) -> Result<(Vec<String>, Vec<Source>)> {
        let (mut paths, mut sources) = (Vec::new(), Vec::new());
        let mut keys: Vec<_> = self.zips.keys().copied().collect();
        keys.sort();
        for asset in keys {
            let archive = self.zips.get_mut(&asset).unwrap();
            ensure!(archive.len() <= MAX_ENTRIES, "The download holds too many files");
            for index in 0..archive.len() {
                let file = archive.by_index(index)?;
                if file.is_dir() || is_symlink(&file) {
                    continue;
                }
                let Some(path) = file.enclosed_name() else {
                    bail!("The download has an unsafe path: {}", file.name());
                };
                let path = path
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                paths.push(path);
                sources.push(Source::Zip { asset, index });
            }
        }
        let mut loose: Vec<_> = self.loose.keys().copied().collect();
        loose.sort();
        for asset in loose {
            paths.push(names[&asset].clone());
            sources.push(Source::Loose { asset });
        }
        Ok((paths, sources))
    }

    fn extract(&mut self, source: Source, to: &Path, total: &mut u64) -> Result<()> {
        let mut out = File::create(to).with_context(|| format!("Writing {}", to.display()))?;
        let copied = match source {
            Source::Zip { asset, index } => {
                let archive = self.zips.get_mut(&asset).unwrap();
                let file = archive.by_index(index)?;
                ensure!(file.size() <= MAX_ENTRY, "{} is too large", file.name());
                io::copy(&mut file.take(MAX_ENTRY + 1), &mut out)?
            }
            Source::Loose { asset } => {
                let file = self.loose.get_mut(&asset).unwrap();
                file.rewind()?;
                io::copy(&mut file.take(MAX_ENTRY + 1), &mut out)?
            }
        };
        ensure!(copied <= MAX_ENTRY, "A file in the download is too large");
        *total += copied;
        ensure!(*total <= MAX_TOTAL, "The download unpacks too large");
        out.sync_all()?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Install, update, remove
// ---------------------------------------------------------------------------

/// Installs (or updates) one store item. Returns what was done, for the page.
pub fn install(app: &AppHandle, base: &Path, config: &Config, id: &str) -> Result<String> {
    let catalog = load_catalog(base)?;
    let entry = catalog.find(id)?.clone();
    ensure!(
        !entry.manual,
        "{} is installed from its own page, not by the store. Open its page.",
        entry.name
    );
    let roots = Roots::new(config)?;
    let manifest = load_manifest(&roots.runner)?;
    for need in &entry.needs {
        if !met(config, &manifest, need) {
            let loader = need_name(&catalog, need);
            bail!("{} needs {loader}. Install {loader} first.", entry.name);
        }
    }
    let conflicts = conflicting(&catalog, &entry, config, &manifest);
    if !manifest.items.contains_key(&entry.id) && !conflicts.is_empty() {
        bail!("{} cannot run beside {}. Remove that first.", entry.name, conflicts.join(", "));
    }
    let client = client(Duration::from_secs(600))?;
    progress(app, id, "check", 0, 0);
    let mut cache = load_cache(base);
    let release = fetch_release(&client, &entry, cache.get(id))?;
    cache.insert(id.to_owned(), release.clone());
    let _ = save_cache(base, &cache);

    let staging = roots.runner.join(STAGING);
    if mods::metadata(&staging)?.is_some() {
        fs::remove_dir_all(&staging).context("Clearing an earlier download")?;
    }
    fs::create_dir(&staging).context("Preparing the download")?;
    let result = install_from(app, &client, &entry, &release, &roots, &staging, &catalog);
    let _ = fs::remove_dir_all(&staging);
    result
}

fn install_from(
    app: &AppHandle,
    client: &Client,
    entry: &Entry,
    release: &Release,
    roots: &Roots,
    staging: &Path,
    catalog: &Catalog,
) -> Result<String> {
    let mut download = Download {
        zips: HashMap::new(),
        loose: HashMap::new(),
    };
    let mut names = HashMap::new();
    for (index, asset) in choose_assets(entry, release)? {
        let file = fetch_asset(app, client, entry, asset, staging)?;
        names.insert(index, asset.name.clone());
        if glob("*.zip", &asset.name) {
            download
                .zips
                .insert(index, zip::ZipArchive::new(file).context("Opening the download")?);
        } else {
            ensure!(
                mods::safe_name(&asset.name),
                "Unsafe download name: {}",
                asset.name
            );
            download.loose.insert(index, file);
        }
    }
    let (paths, sources) = download.files(&names)?;
    let planned: Vec<Planned> = layout(entry, &paths)?
        .into_iter()
        .map(|(i, root, rel)| Planned {
            source: sources[i],
            from: paths[i].clone(),
            root,
            rel,
        })
        .collect();
    ensure!(
        !planned.is_empty(),
        "Nothing in {} {} goes into VIbe's folders",
        entry.name,
        release.version
    );

    let mut manifest = load_manifest(&roots.runner)?;
    let previous = manifest.items.get(&entry.id).cloned();
    let ours: HashMap<String, Option<String>> = previous
        .iter()
        .flat_map(|i| &i.files)
        .map(|r| (lower(&r.path), r.sha256.clone()))
        .collect();
    let owners: HashMap<String, &str> = manifest
        .items
        .iter()
        .filter(|(other, _)| **other != entry.id)
        .flat_map(|(other, item)| item.files.iter().map(move |r| (lower(&r.path), other.as_str())))
        .collect();

    // Check every file before writing any.
    let mut seen = HashMap::new();
    let mut steps = Vec::new();
    for item in &planned {
        let path = check_target(entry, roots, item.root, &item.rel)?;
        let rel = rel_string(roots, &path);
        ensure!(
            seen.insert(lower(&rel), ()).is_none(),
            "{} has two files for {rel}",
            entry.name
        );
        let name = item.rel.last().unwrap().clone();
        let found = existing(&path)?;
        let mine = ours.get(&lower(&rel));
        if let (Some(owner), false) = (owners.get(&lower(&rel)), shared(entry, &name)) {
            let other = catalog.find(owner).map_or(*owner, |e| e.name.as_str());
            bail!("{rel} belongs to {other}. Remove {other} first.");
        }
        // Keep what the user (or another mod) has there, where it matters.
        let keep = match &found {
            None => false,
            Some(found) if is_setting(entry, &name) || shared(entry, &name) => {
                let unchanged = matches!(mine, Some(Some(hash)) if hash_file(found)? == *hash);
                !unchanged && !(shared(entry, &name) && listed(&entry.replace, &name))
            }
            Some(_) => false,
        };
        steps.push((item, path, rel, found, keep));
    }

    // Unpack beside the targets, then swap them in.
    let mut total = 0;
    let mut records = Vec::new();
    progress(app, &entry.id, "install", 0, steps.len() as u64);
    for (n, (item, path, rel, found, keep)) in steps.iter().enumerate() {
        if *keep {
            records.push(Record {
                path: rel.clone(),
                sha256: None,
            });
            continue;
        }
        let temp = staging.join(format!("{n}.part"));
        download
            .extract(item.source, &temp, &mut total)
            .with_context(|| format!("Unpacking {}", item.from))?;
        let hash = hash_file(&temp)?;
        // A file the user switched off stays off.
        let target = match found {
            Some(found) if found != path => found.clone(),
            _ => path.clone(),
        };
        if let Some(found) = found {
            fs::remove_file(found).with_context(|| {
                format!("Replacing {}. Close the game and try again.", found.display())
            })?;
        }
        mods::create_dir(target.parent().unwrap())?;
        fs::rename(&temp, &target).with_context(|| format!("Placing {}", target.display()))?;
        records.push(Record {
            path: rel.clone(),
            sha256: Some(hash),
        });
        progress(app, &entry.id, "install", n as u64 + 1, steps.len() as u64);
    }

    // Files the old version had and this one has not.
    let mut leftovers = 0;
    if let Some(previous) = &previous {
        for record in &previous.files {
            if seen.contains_key(&lower(&record.path)) {
                continue;
            }
            if !take_back(roots, &manifest, &entry.id, record)? {
                leftovers += 1;
            }
        }
    }
    manifest.items.insert(
        entry.id.clone(),
        Installed {
            name: entry.name.clone(),
            version: release.version.clone(),
            installed: now(),
            files: records,
            adopted: false,
        },
    );
    save_manifest(&roots.runner, &manifest)?;
    let verb = match &previous {
        Some(p) if p.version != release.version => "Updated",
        Some(_) => "Reinstalled",
        None => "Installed",
    };
    let mut message = format!("{verb} {} {}.", entry.name, release.version);
    if leftovers > 0 {
        message.push_str(&format!(" {leftovers} changed file(s) of the old version were kept."));
    }
    Ok(message)
}

/// Deletes one recorded file if it is still as the store left it and no
/// other installed item has it. False when it was kept.
fn take_back(roots: &Roots, manifest: &Manifest, id: &str, record: &Record) -> Result<bool> {
    let Some(hash) = &record.sha256 else {
        return Ok(true);
    };
    let others = manifest.items.iter().any(|(other, item)| {
        other != id
            && item
                .files
                .iter()
                .any(|r| r.path.eq_ignore_ascii_case(&record.path))
    });
    if others {
        return Ok(true);
    }
    let parts: Vec<&str> = record.path.split('/').collect();
    ensure!(
        parts.iter().all(|p| mods::safe_name(p) && *p != ".."),
        "Invalid path in {MANIFEST}"
    );
    let path = parts.iter().fold(roots.runner.clone(), |p, part| p.join(part));
    let Some(found) = existing(&path)? else {
        return Ok(true);
    };
    if hash_file(&found)? != *hash {
        return Ok(false);
    }
    fs::remove_file(&found)
        .with_context(|| format!("Removing {}. Close the game and try again.", found.display()))?;
    prune(roots, found.parent().unwrap());
    Ok(true)
}

/// Deletes a file of a mod the store took in, unless another item has it.
fn drop_found(roots: &Roots, manifest: &Manifest, id: &str, record: &Record) -> Result<()> {
    let others = manifest.items.iter().any(|(other, item)| {
        other != id
            && item
                .files
                .iter()
                .any(|r| r.path.eq_ignore_ascii_case(&record.path))
    });
    if others {
        return Ok(());
    }
    let parts: Vec<&str> = record.path.split('/').collect();
    ensure!(
        parts.iter().all(|p| mods::safe_name(p) && *p != ".."),
        "Invalid path in {MANIFEST}"
    );
    let path = parts
        .iter()
        .fold(roots.runner.clone(), |p, part| p.join(part));
    if let Some(found) = existing(&path)? {
        fs::remove_file(&found).with_context(|| {
            format!(
                "Removing {}. Close the game and try again.",
                found.display()
            )
        })?;
        prune(roots, found.parent().unwrap());
    }
    Ok(())
}

/// Removes folders a mod's files left empty, up to (not including) the roots.
fn prune(roots: &Roots, mut dir: &Path) {
    let stops = [
        roots.runner.clone(),
        roots.runner.join("mods"),
        roots.plugins.clone(),
        roots.scripts.clone(),
    ];
    while dir.starts_with(&roots.runner) && !stops.iter().any(|s| s == dir) {
        if fs::remove_dir(dir).is_err() {
            break;
        }
        let Some(parent) = dir.parent() else { break };
        dir = parent;
    }
}

pub fn remove(base: &Path, config: &Config, id: &str) -> Result<String> {
    let roots = Roots::new(config)?;
    let mut manifest = load_manifest(&roots.runner)?;
    let item = manifest
        .items
        .get(id)
        .cloned()
        .context("The store did not install this mod")?;
    if let Ok(catalog) = load_catalog(base)
        && let Ok(entry) = catalog.find(id)
    {
        let users = users_of(&catalog, &manifest, entry);
        ensure!(
            users.is_empty(),
            "{} is needed by {}. Remove those first.",
            entry.name,
            users.join(", ")
        );
    }
    let mut kept = 0;
    for record in &item.files {
        if item.adopted {
            // A mod the store took in: its files are the mod's own, so they go.
            drop_found(&roots, &manifest, id, record)?;
        } else if !take_back(&roots, &manifest, id, record)? {
            kept += 1;
        }
    }
    manifest.items.remove(id);
    save_manifest(&roots.runner, &manifest)?;
    let mut message = format!("Removed {}.", item.name);
    if kept > 0 {
        message.push_str(&format!(" {kept} changed file(s) were kept."));
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(json: &str) -> Entry {
        serde_json::from_str(json).unwrap()
    }

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn placed(e: &Entry, list: &[&str]) -> Vec<String> {
        let p = paths(list);
        layout(e, &p)
            .unwrap()
            .into_iter()
            .map(|(_, root, rel)| format!("{root:?}:{}", rel.join("/")))
            .collect()
    }

    #[test]
    fn globs_match_names_and_folders() {
        assert!(glob("*.zip", "Mod-1.0.ZIP"));
        assert!(glob("bin/**", "bin/plugins/a.asi"));
        assert!(glob("**/ViceHook.dll", "bin/vicehook.dll"));
        assert!(glob("**/ViceHook.dll", "ViceHook.dll"));
        assert!(!glob("*.zip", "a/b.zip"));
        assert!(glob("Overlay-*-win64.zip", "Overlay-v1.2.0-win64.zip"));
    }

    #[test]
    fn a_bin_folder_maps_onto_vibes_folder() {
        let e = entry(r#"{"id":"a","name":"A","repo":"o/r","needs":["vise"]}"#);
        assert_eq!(
            placed(
                &e,
                &[
                    "install.bat",
                    "README.md",
                    "bin/scripts/Fly.luau",
                    "bin/plugins/Fly.asi",
                    "bin/plugins/Fly/Fly.ini"
                ]
            ),
            ["Scripts:Fly.luau", "Plugins:Fly.asi", "Plugins:Fly/Fly.ini"]
        );
    }

    #[test]
    fn a_mods_folder_goes_to_mods_and_nothing_else() {
        let e = entry(r#"{"id":"a","name":"A","repo":"o/r","needs":["vicehook"]}"#);
        assert_eq!(
            placed(
                &e,
                &["Mod-v1/README.md", "Mod-v1/mods/Mod.asi", "Mod-v1/mods/Mod/data.json", "Mod-v1/src/x.rs"]
            ),
            ["Mods:Mod.asi", "Mods:Mod/data.json"]
        );
    }

    #[test]
    fn plugins_folders_take_only_vise_files_and_loose_settings() {
        let e = entry(r#"{"id":"a","name":"A","repo":"o/r","needs":["vise"]}"#);
        assert_eq!(
            placed(
                &e,
                &["plugins/m.asi", "plugins/m_core/m.dll", "assets/a.png", "source/x.cpp", "m.ini", "README.md"]
            ),
            ["Plugins:m.asi", "Plugins:m_core/m.dll", "Runner:m.ini"]
        );
    }

    #[test]
    fn loose_files_go_to_the_mods_loader() {
        let vise = entry(r#"{"id":"a","name":"A","repo":"o/r","needs":["vise"]}"#);
        assert_eq!(
            placed(&vise, &["Overlay-v1/Overlay.asi", "Overlay-v1/README.md", "Overlay-v1/LICENSE"]),
            ["Plugins:Overlay.asi"]
        );
        let native = entry(r#"{"id":"a","name":"A","repo":"o/r"}"#);
        assert_eq!(
            placed(&native, &["Route.dll", "route.ini", "README.txt"]),
            ["Mods:Route.dll", "Mods:route.ini"]
        );
    }

    #[test]
    fn place_rules_choose_the_folder() {
        let e = entry(
            r#"{"id":"a","name":"A","repo":"o/r","place":[
            {"from":"menu_core.dll","to":"mods/menu"},{"from":"*.dll","to":"mods"}]}"#,
        );
        assert_eq!(
            placed(&e, &["menu.dll", "menu_core.dll"]),
            ["Mods:menu.dll", "Mods:menu/menu_core.dll"]
        );
        let branch = entry(
            r#"{"id":"a","name":"A","repo":"o/r","place":[{"from":"mod/*.asi","to":"plugins"}]}"#,
        );
        assert_eq!(
            placed(&branch, &["Repo-abc/mod/lead.asi", "Repo-abc/mod/winmm.dll", "Repo-abc/Install.cmd"]),
            ["Plugins:lead.asi"]
        );
    }

    #[test]
    fn what_a_rule_leaves_out_is_not_placed() {
        let e = entry(r#"{"id":"v","name":"V","repo":"o/r","skip":["plugins/input.*"],"place":[{"from":"plugins/**","to":"plugins"}]}"#);
        assert_eq!(placed(&e, &["plugins/menu.asi", "plugins/input.asi", "plugins/input.ini"]), ["Plugins:menu.asi"]);
    }

    /// VISE's keyboard and mouse plugin takes the mouse from VIbe's own.
    #[test]
    fn the_loader_leaves_the_mouse_to_vibe() {
        let rules = rules().unwrap();
        let vise = rules.components.iter().find(|c| c.provides.as_deref() == Some("vise")).unwrap();
        let placed = placed(vise, &["B/vise_core.dll", "B/plugins/vise-luau.asi", "B/plugins/vise-mnk.asi", "B/plugins/vise-mnk.ini"]);
        assert!(placed.iter().any(|p| p.contains("vise-luau.asi")), "{placed:?}");
        assert!(!placed.iter().any(|p| p.contains("vise-mnk")), "{placed:?}");
    }

    #[test]
    fn a_rule_can_rename_a_file() {
        let e = entry(
            r#"{"id":"a","name":"A","repo":"o/r","place":[
            {"from":"proxy.dll","to":"mods","as":"Menu.dll"},{"from":"data/**","to":"mods/data"}]}"#,
        );
        assert_eq!(
            placed(&e, &["proxy.dll", "data/x.json", "Install.cmd"]),
            ["Mods:Menu.dll", "Mods:data/x.json"]
        );
    }

    #[test]
    fn the_first_asset_pattern_that_matches_wins() {
        let e = entry(r#"{"id":"a","name":"A","repo":"o/r","assets":["Mod-*-plain.zip","Mod-*-full.zip"]}"#);
        let asset = |name: &str| Asset { name: name.into(), url: String::new(), size: 0 };
        let release = Release {
            version: "1".into(),
            published: String::new(),
            notes: String::new(),
            assets: vec![asset("Mod-1-full.zip"), asset("Mod-1-plain.zip"), asset("SHA256SUMS.txt")],
            etag: None,
            fetched: 0,
            key: String::new(),
        };
        let picked = choose_assets(&e, &release).unwrap();
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].1.name, "Mod-1-plain.zip");
    }

    #[test]
    fn a_root_marker_picks_the_folder() {
        let e = entry(
            r#"{"id":"v","name":"VISE","repo":"o/r","provides":"vise","root":"vise_core.dll","place":[
            {"from":"vise_core.dll","to":"runner"},{"from":"xinput1_4.dll","to":"runner"},
            {"from":"plugins/**","to":"plugins"}]}"#,
        );
        assert_eq!(
            placed(
                &e,
                &["Bundle/Install-VISE.cmd", "Bundle/bin/vise_core.dll", "Bundle/bin/xinput1_4.dll", "Bundle/bin/plugins/vise-menu.asi"]
            ),
            ["Runner:vise_core.dll", "Runner:xinput1_4.dll", "Plugins:vise-menu.asi"]
        );
    }

    struct Fixture {
        _temp: tempfile::TempDir,
        roots: Roots,
    }

    fn fixture() -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let runner = temp.path().join("app");
        fs::create_dir_all(runner.join("mods")).unwrap();
        Fixture {
            roots: Roots {
                plugins: runner.join("plugins"),
                scripts: runner.join("scripts"),
                runner,
            },
            _temp: temp,
        }
    }

    #[test]
    fn runtime_files_and_folders_are_refused() {
        let f = fixture();
        let e = entry(r#"{"id":"a","name":"A","repo":"o/r"}"#);
        let target = |root, rel: &[&str]| {
            check_target(&e, &f.roots, root, &rel.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        };
        assert!(target(Root::Mods, &["Route.dll"]).is_ok());
        assert!(target(Root::Mods, &["helper.exe"]).is_err());
        assert!(target(Root::Runner, &["xinput1_4.dll"]).is_err());
        assert!(target(Root::Runner, &["D3D12", "D3D12Core.dll"]).is_err());
        assert!(target(Root::Plugins, &["Companion", "Companion.exe"]).is_ok());
        assert!(target(Root::Mods, &["..", "x.dll"]).is_err());
        let vise = entry(r#"{"id":"v","name":"VISE","repo":"o/r","provides":"vise"}"#);
        assert!(check_target(&vise, &f.roots, Root::Runner, &["xinput1_4.dll".into()]).is_ok());
    }

    #[test]
    fn take_back_keeps_changed_files_and_prunes_empty_folders() {
        let f = fixture();
        let dir = f.roots.runner.join("mods").join("Mod");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.asi"), b"one").unwrap();
        fs::write(f.roots.runner.join("mods").join("b.ini"), b"edited").unwrap();
        let record = |path: &str, body: &[u8]| Record {
            path: path.into(),
            sha256: Some(format!("{:x}", Sha256::digest(body))),
        };
        let manifest = Manifest::default();
        assert!(take_back(&f.roots, &manifest, "m", &record("mods/Mod/a.asi", b"one")).unwrap());
        assert!(!dir.exists(), "the empty folder goes too");
        assert!(f.roots.runner.join("mods").exists(), "the mods folder stays");
        assert!(!take_back(&f.roots, &manifest, "m", &record("mods/b.ini", b"default")).unwrap());
        assert!(f.roots.runner.join("mods").join("b.ini").exists());
    }

    #[test]
    fn a_mod_placed_by_hand_is_taken_in_and_updates_later() {
        let f = fixture();
        fs::create_dir_all(&f.roots.plugins).unwrap();
        fs::create_dir_all(&f.roots.scripts).unwrap();
        fs::write(f.roots.plugins.join("my-mod.asi"), b"x").unwrap();
        fs::write(f.roots.scripts.join("my_mod.luau"), b"y").unwrap();
        let catalog: Catalog = serde_json::from_str(
            r#"{"schema":"vibe.mod-store.v1","mods":[
                {"id":"my-mod","name":"My Mod","repo":"o/r"},
                {"id":"other","name":"Other","repo":"o/s"}]}"#,
        )
        .unwrap();
        let release = |e: &Entry, v: &str| Release {
            version: v.into(),
            published: String::new(),
            notes: String::new(),
            assets: Vec::new(),
            etag: None,
            fetched: 0,
            key: lookup_key(e),
        };
        let mut cache = HashMap::new();
        cache.insert("my-mod".to_owned(), release(&catalog.mods[0], "1.0"));
        cache.insert("other".to_owned(), release(&catalog.mods[1], "2.0"));
        let mut manifest = Manifest::default();
        assert!(adopt_into(&catalog, &f.roots, &mut manifest, &cache));
        let item = &manifest.items["my-mod"];
        assert!(item.adopted);
        assert_eq!(item.version, "1.0");
        let paths: Vec<&str> = item.files.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, ["plugins/my-mod.asi", "scripts/my_mod.luau"]);
        assert!(
            !manifest.items.contains_key("other"),
            "nothing of it is there"
        );
        // Taken in once; a newer release is then an update.
        assert!(!adopt_into(&catalog, &f.roots, &mut manifest, &cache));
        // Removing it deletes its files, so it is not taken in again.
        for record in &manifest.items["my-mod"].files.clone() {
            drop_found(&f.roots, &manifest, "my-mod", record).unwrap();
        }
        assert!(!f.roots.plugins.join("my-mod.asi").exists());
        manifest.items.remove("my-mod");
        assert!(!adopt_into(&catalog, &f.roots, &mut manifest, &cache));
    }

    #[test]
    fn a_switched_off_file_is_found() {
        let f = fixture();
        let path = f.roots.runner.join("mods").join("m.dll");
        fs::write(f.roots.runner.join("mods").join("m.dll.disabled"), b"x").unwrap();
        assert_eq!(
            existing(&path).unwrap().unwrap(),
            f.roots.runner.join("mods").join("m.dll.disabled")
        );
    }

    #[test]
    fn catalog_checks_ids_repositories_needs_and_categories() {
        let check = |text: &str| parse_catalog(text, "test").and_then(|c| check_catalog(&c));
        assert!(
            check(r#"{"schema":"vibe.mod-store.v1","mods":[{"id":"a","name":"A","repo":"o/r","needs":["vise"],"category":"fun"}]}"#).is_err(),
            "nothing provides vise"
        );
        assert!(check(r#"{"schema":"vibe.mod-store.v1","mods":[{"id":"a","name":"A","repo":"../x","category":"fun"}]}"#).is_err());
        assert!(check(r#"{"schema":"vibe.mod-store.v1","mods":[{"id":"a","name":"A","repo":"o/r"}]}"#).is_err(), "no category");
        check(
            r#"{"schema":"vibe.mod-store.v1","components":[{"id":"vise","name":"VISE","repo":"o/v","provides":"vise"}],
            "mods":[{"id":"a","name":"A","repo":"o/r","needs":["vise"],"category":"fun"}]}"#,
        )
        .unwrap();
    }

    fn two_mods() -> (Rules, serde_json::Value) {
        let key = |id: &str, forge: &str, repo: &str| key_of(id, forge, repo);
        let rules = serde_json::from_value(serde_json::json!({
            "schema": RULES_SCHEMA,
            "components": [],
            "own": {},
            "mods": {
                key("one", "github", "o/one"): { "assets": ["one-*.zip"], "conflicts": [key("two", "gitlab", "o/two"), "vicehook"] },
                key("two", "gitlab", "o/two"): {},
            },
        }))
        .unwrap();
        let list = serde_json::json!({ "mods": [
            { "id": "one", "name": " A\u{202e} mod\n<b> ", "repo": "O/One", "category": "fun",
              "gh": { "description": null, "lead": "Does x", "release": { "tag": "v1.1", "at": "2026-12-01T00:00:00Z" } } },
            { "id": "two", "name": "Two", "repo": "o/two", "forge": "gitlab", "category": "other" },
            { "id": "three", "name": "Not looked at", "repo": "o/three", "category": "fun" },
        ] });
        (rules, list)
    }

    #[test]
    fn only_mods_with_a_rule_are_taken_from_the_list() {
        let (rules, list) = two_mods();
        let mods = read_list(&list, &rules).unwrap();
        assert_eq!(mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        assert_eq!((mods[0].name.as_str(), mods[0].author.as_str()), ("A mod <b>", "O"));
        assert_eq!((mods[0].version.as_deref(), mods[0].summary.as_str()), (Some("v1.1"), "Does x"));
        let entries = listed_mods(&rules, &mods);
        assert_eq!(entries[0].conflicts, ["two", "vicehook"]);
        assert!(!entries[0].manual);
        assert!(entries[1].manual, "only GitHub's releases are downloaded");
        assert_eq!(page_of(&entries[1].forge, &entries[1].repo).unwrap(), "https://gitlab.com/o/two");
        assert!(page_of("radicle", "o/r").is_none());
        assert!(page_of("github", "o/r/../x").is_none());
    }

    #[test]
    fn a_changed_repository_takes_a_mod_out_of_the_store() {
        let (rules, mut list) = two_mods();
        list["mods"][0]["repo"] = "someone/else".into();
        list["mods"][1]["hidden"] = true.into();
        assert!(read_list(&list, &rules).unwrap().is_empty());
        assert!(read_list(&serde_json::json!({}), &rules).is_err());
    }

    #[test]
    fn the_launchers_rules_can_be_used() {
        let rules = rules().unwrap();
        for provides in ["vise", "vicehook"] {
            assert!(rules.components.iter().any(|c| c.provides.as_deref() == Some(provides)));
        }
        assert!(!rules.mods.is_empty());
        for key in rules.mods.keys() {
            assert!(key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()), "{key}");
        }
        for (id, rule) in &rules.own {
            assert!(own_id(id) == *id && !rule.summary.is_empty(), "{id}");
        }
        for (key, rule) in rules.mods.iter().chain(&rules.own) {
            assert!(rule.manual || !rule.assets.is_empty(), "{key} says nothing about its download");
            for need in &rule.needs {
                assert!(["vise", "vicehook"].contains(&need.as_str()) || rules.own.contains_key(key) && rules.own.contains_key(need), "{key}: {need}");
            }
            for conflict in &rule.conflicts {
                assert!(rules.mods.contains_key(conflict) || ["vise", "vicehook"].contains(&conflict.as_str()), "{key}");
            }
            for place in &rule.place {
                root_of(&place.to).unwrap();
                assert!(place.rename.as_deref().is_none_or(mods::safe_name), "{key}");
            }
        }
    }

    #[test]
    fn a_users_catalog_adds_its_own_mods_only() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("mod-store")).unwrap();
        fs::write(
            catalog_path(temp.path()),
            r#"{"schema":"vibe.mod-store.v1","mods":[
                {"id":"vise","name":"Mine","repo":"o/r"},
                {"id":"my-mod","name":"My mod","repo":"o/m","needs":["vise"]}]}"#,
        )
        .unwrap();
        let catalog = load_catalog(temp.path()).unwrap();
        assert_ne!(catalog.find("vise").unwrap().name, "Mine");
        assert_eq!(catalog.find("my-mod").unwrap().category, DEFAULT_CATEGORY);
    }

    #[test]
    fn vibes_own_projects_have_a_tab_of_their_own() {
        let page = serde_json::json!([
            { "full_name": "Temerarious/VIbe", "description": "The layer" },
            { "full_name": "Temerarious/GraVIty", "description": "The layer" },
            { "full_name": "Temerarious/Vibestation", "description": null },
            { "full_name": "Temerarious/New-Thing", "description": " Does\n x " },
            { "full_name": "Temerarious/A-Fork", "fork": true },
            { "full_name": "Someone/Else" },
            { "full_name": "Temerarious/../x" },
        ]);
        let projects = read_projects(&page).unwrap();
        assert_eq!(projects.iter().map(|p| p.repo.as_str()).collect::<Vec<_>>(), ["Temerarious/New-Thing", "Temerarious/Vibestation"]);
        assert!(read_projects(&serde_json::json!({ "message": "no" })).is_err());

        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("mod-store")).unwrap();
        let kept = Projects { schema: OWN_SCHEMA.into(), fetched: now(), projects };
        fs::write(projects_path(temp.path()), serde_json::to_vec(&kept).unwrap()).unwrap();
        // (No other mod gets into the tab, whatever it says.)
        let own = r#"{"schema":"vibe.mod-store.v1","mods":[{"id":"x","name":"X","repo":"o/x","category":"vibe"}]}"#;
        fs::write(catalog_path(temp.path()), own).unwrap();
        let catalog = load_catalog(temp.path()).unwrap();
        let tab: Vec<_> = catalog.mods.iter().filter(|m| m.category == OWN).collect();
        assert_eq!(tab.iter().map(|m| (m.name.as_str(), m.manual)).collect::<Vec<_>>(), [("New Thing", true), ("Vibestation", false)]);
        assert_eq!(tab[0].summary, "Does x");
        assert!(!tab[1].summary.is_empty());
        assert_eq!(catalog.find("x").unwrap().category, DEFAULT_CATEGORY);
    }

    #[test]
    fn vibe_music_goes_into_the_plugins_folder() {
        let rule = own_entries(&rules().unwrap(), &[Project { repo: "Temerarious/VIbe-Music".into(), summary: String::new() }]).remove(0);
        assert!(!rule.manual && rule.id == crate::music::ID && rule.needs == ["vise"]);
        let list = ["plugins/vibe-music.asi", "plugins/vibe-music/vibe-music.exe", "plugins/vibe-music/README.md", "plugins/vibe-music/LICENSES.txt"];
        assert_eq!(
            layout(&rule, &paths(&list)).unwrap().into_iter().map(|(_, root, rel)| format!("{root:?}/{}", rel.join("/"))).collect::<Vec<_>>(),
            ["Plugins/vibe-music.asi", "Plugins/vibe-music/vibe-music.exe", "Plugins/vibe-music/README.md", "Plugins/vibe-music/LICENSES.txt"]
        );
    }

    #[test]
    fn a_console_mods_programs_go_beside_the_layer() {
        let rule = own_entries(&rules().unwrap(), &[Project { repo: "Temerarious/Vibestation".into(), summary: String::new() }]).remove(0);
        let list = ["plugins/vibestation5.asi", "scripts/vibestation5.luau", "scripts/vibestation5/art/a.jpg", "VIbeStation5/vs5-host.exe", "VIbeStation5/get-cores.ps1"];
        assert_eq!(
            layout(&rule, &paths(&list)).unwrap().into_iter().map(|(_, root, rel)| format!("{root:?}/{}", rel.join("/"))).collect::<Vec<_>>(),
            ["Plugins/vibestation5.asi", "Scripts/vibestation5.luau", "Scripts/vibestation5/art/a.jpg", "Runner/VIbeStation5/vs5-host.exe", "Runner/VIbeStation5/get-cores.ps1"]
        );
    }

    #[test]
    fn of_a_mod_for_two_loaders_only_vises_part_is_placed() {
        let rule = own_entries(&rules().unwrap(), &[Project { repo: "Temerarious/VIbe-Together".into(), summary: String::new() }]).remove(0);
        assert!(!rule.manual);
        for top in ["", "VIbe-Together-1.5.0/"] {
            let list = ["README.md", "ViceHook/vibe-together.asi", "loaders/VISE/VISE.zip", "plugins/vibe-together.asi", "scripts/lib/a.luau"].map(|p| format!("{top}{p}"));
            let placed = layout(&rule, &list).unwrap().into_iter().map(|(_, root, rel)| format!("{root:?}/{}", rel.join("/")));
            assert_eq!(placed.collect::<Vec<_>>(), ["Plugins/vibe-together.asi", "Scripts/lib/a.luau"]);
        }
    }

    #[test]
    fn a_project_that_needs_another_waits_for_it_and_leaves_its_files_alone() {
        let project = |repo: &str| Project { repo: format!("Temerarious/{repo}"), summary: String::new() };
        let mods = own_entries(&rules().unwrap(), &[project("VIbe-Roster"), project("VIbe-Together")]);
        let list = ["plugins/extra-characters.asi", "plugins/vibe-together.asi", "plugins/modmee_core/modmee_core.dll", "scripts/vibe_together.luau", "README.md", "licenses/vise.txt"];
        let placed = layout(&mods[0], &paths(&list)).unwrap().into_iter().map(|(_, root, rel)| format!("{root:?}/{}", rel.join("/")));
        assert_eq!(placed.collect::<Vec<_>>(), ["Plugins/extra-characters.asi"]);

        let mut catalog: Catalog = serde_json::from_str(r#"{"schema":"vibe.mod-store.v1","mods":[]}"#).unwrap();
        // The project it needs may be gone from the account: the store still opens.
        catalog.mods = vec![mods[0].clone()];
        check_catalog(&catalog).unwrap();
        assert_eq!(need_name(&catalog, "vibe-together"), "vibe-together");
        catalog.mods = mods;
        assert_eq!(need_name(&catalog, "vibe-together"), "VIbe Together");

        let mut manifest = Manifest::default();
        let config = Config::default();
        let there = |name: &str| Installed { name: name.into(), version: "1".into(), installed: 0, files: Vec::new(), adopted: false };
        assert!(!met(&config, &manifest, "vibe-together"));
        manifest.items.insert("vibe-together".into(), there("a"));
        assert!(met(&config, &manifest, "vibe-together"));
        assert!(users_of(&catalog, &manifest, &catalog.mods[1]).is_empty());
        manifest.items.insert("vibe-roster".into(), there("b"));
        assert_eq!(users_of(&catalog, &manifest, &catalog.mods[1]), ["VIbe Roster"]);
    }

    #[test]
    fn a_v_before_the_version_is_no_update() {
        assert_eq!(bare("v1.2.0"), bare("1.2.0"));
        assert_ne!(bare("1.2.0"), bare("1.2.1"));
    }

    /// Reads the real list: `cargo test -- --ignored the_real_list`.
    #[test]
    #[ignore = "needs the internet"]
    fn the_real_list_has_mods_for_the_rules() {
        let temp = tempfile::tempdir().unwrap();
        update_list(temp.path(), true).unwrap();
        let catalog = load_catalog(temp.path()).unwrap();
        check_catalog(&catalog).unwrap();
        let count = |c: &str| catalog.mods.iter().filter(|m| m.category == c).count();
        println!("{} of {} rules have a listed mod", catalog.mods.len(), rules().unwrap().mods.len());
        for category in CATEGORIES {
            println!("{category}: {}", count(category));
        }
        assert!(!catalog.mods.is_empty());
    }

    /// `VIbe_STORE_CATALOG=<folder with mod-store/catalog.json> cargo test -- --ignored`
    #[test]
    #[ignore]
    fn a_users_catalog_loads() {
        let base = PathBuf::from(std::env::var_os("VIbe_STORE_CATALOG").expect("set VIbe_STORE_CATALOG"));
        let catalog = load_catalog(&base).unwrap();
        assert!(!catalog.mods.is_empty());
    }

    /// A mod may bring what `Tools > Mod Settings` says of it, and nothing else that way.
    #[test]
    fn a_download_can_describe_its_settings() {
        let rule = own_entries(&rules().unwrap(), &[Project { repo: "Temerarious/VIbe-Music".into(), summary: String::new() }]).remove(0);
        let list: Vec<String> = ["plugins/vibe-music.asi", "mod-settings/x.json", "mod-settings/x.dll", "mod-settings/deep/x.json"].map(String::from).to_vec();
        let placed: Vec<String> = layout(&rule, &list).unwrap().into_iter().map(|(_, root, rel)| format!("{root:?}/{}", rel.join("/"))).collect();
        assert_eq!(placed, ["Plugins/vibe-music.asi", "Runner/mod-settings/x.json"]);
    }
}
