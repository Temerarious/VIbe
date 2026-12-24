//! Translation Bases: compatibility-layer engine (VIbe) managed from the top of
//! the Downloads Manager with GitHub update checks.
//!
//! VIbe shares the launcher's verified runtimes (`D3D12/`, `SDL3.dll`, `dlss/`,
//! `fsr/`, `xess/`, `streamline/`, `mfg/`), `mods/`, VISE (`plugins/`, `scripts/`),
//! and `data/`.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Write},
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
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::{AppHandle, Emitter, config::Config, mods, process, updater};

const MANIFEST_SCHEMA: &str = "vibe.translation-bases.v1";
const MANIFEST_FILE: &str = "vibe-bases.json";
const CACHE_FILE: &str = "bases-cache.json";
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;

pub const DEFAULT_BASE_ID: &str = "vibe";

#[derive(Debug, Clone, Copy)]
pub struct BaseSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub author: &'static str,
    pub repo: &'static str,
    pub badge: &'static str,
    pub summary: &'static str,
    pub env_prefix: &'static str,
    pub assets: &'static [&'static str],
    pub builtin: bool,
}

pub const BASES: &[BaseSpec] = &[
    BaseSpec {
        id: "vibe",
        name: "VIbe",
        author: "Temerarious",
        repo: "Temerarious/VIbe",
        badge: "Default",
        summary: "VIbe's built-in translation base with integrated phone, launcher, and updater support.",
        env_prefix: "VIbe_",
        assets: &[],
        builtin: true,
    },
];

pub fn find_spec(id: &str) -> Option<&'static BaseSpec> {
    BASES.iter().find(|b| b.id.eq_ignore_ascii_case(id))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseView {
    pub id: String,
    pub name: String,
    pub author: String,
    pub repo: String,
    pub badge: String,
    pub summary: String,
    pub builtin: bool,
    pub installed: bool,
    pub active: bool,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub published: Option<String>,
    pub update_available: bool,
    pub folder: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedBase {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    pub env_prefix: &'static str,
    pub shader_replace: Option<PathBuf>,
    pub cache_dir: PathBuf,
    pub isolated: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema: String,
    #[serde(default)]
    items: BTreeMap<String, InstalledBase>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledBase {
    version: String,
    /// Relative path inside `bases/<id>/` to the runner executable.
    exe: String,
    /// Relative path inside `bases/<id>/` to `shader-replace` if bundled.
    #[serde(default)]
    shader_replace: Option<String>,
    installed_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseCache {
    #[serde(default)]
    items: BTreeMap<String, CachedRelease>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedRelease {
    version: String,
    #[serde(default)]
    published: String,
    asset_name: String,
    asset_url: String,
    #[serde(default)]
    asset_size: u64,
    #[serde(default)]
    etag: Option<String>,
    #[serde(default)]
    fetched: u64,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn base_dir(root: &Path, id: &str) -> PathBuf {
    root.join("bases").join(id)
}

fn load_manifest(root: &Path) -> Manifest {
    let path = root.join(MANIFEST_FILE);
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
        .filter(|m| m.schema == MANIFEST_SCHEMA)
        .unwrap_or_else(|| Manifest {
            schema: MANIFEST_SCHEMA.to_owned(),
            items: BTreeMap::new(),
        })
}

fn save_manifest(root: &Path, manifest: &Manifest) -> Result<()> {
    let path = root.join(MANIFEST_FILE);
    let data = serde_json::to_vec_pretty(manifest)?;
    let tmp = root.join(format!("{MANIFEST_FILE}.tmp"));
    fs::write(&tmp, data).with_context(|| format!("Writing {}", tmp.display()))?;
    fs::rename(&tmp, &path).with_context(|| format!("Updating {}", path.display()))?;
    Ok(())
}

fn load_cache(base: &Path) -> ReleaseCache {
    let path = base.join(CACHE_FILE);
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ReleaseCache>(&bytes).ok())
        .unwrap_or_default()
}

fn save_cache(base: &Path, cache: &ReleaseCache) -> Result<()> {
    let path = base.join(CACHE_FILE);
    let data = serde_json::to_vec_pretty(cache)?;
    let tmp = base.join(format!("{CACHE_FILE}.tmp"));
    fs::write(&tmp, data).with_context(|| format!("Writing {}", tmp.display()))?;
    fs::rename(&tmp, &path).with_context(|| format!("Updating {}", path.display()))?;
    Ok(())
}

fn allowed_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|host| {
            matches!(
                host,
                "api.github.com"
                    | "github.com"
                    | "codeload.github.com"
                    | "objects.githubusercontent.com"
                    | "release-assets.githubusercontent.com"
            )
        })
}

fn http_client(timeout: Duration) -> Result<Client> {
    Client::builder()
        .user_agent(concat!("VIbe-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 8 || !allowed_url(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .context("Preparing HTTP client")
}

fn github_get(
    client: &Client,
    url: &str,
    token: Option<&str>,
    etag: Option<&str>,
    accept_json: bool,
) -> Result<Response> {
    let parsed = reqwest::Url::parse(url).context("Invalid GitHub URL")?;
    ensure!(allowed_url(&parsed), "Translation Base downloads are restricted to GitHub");
    let mut req = client.get(parsed);
    if accept_json {
        req = req
            .header(header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
    }
    if let Some(tok) = token {
        req = req.bearer_auth(tok);
    }
    if let Some(tag) = etag {
        req = req.header(header::IF_NONE_MATCH, tag);
    }
    let response = req.send().context("Reaching GitHub")?;
    ensure!(
        allowed_url(response.url()),
        "GitHub redirected outside allowed download hosts"
    );
    let status = response.status();
    if status == StatusCode::FORBIDDEN || status == StatusCode::TOO_MANY_REQUESTS {
        let left = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok());
        if left == Some("0") || status == StatusCode::TOO_MANY_REQUESTS {
            bail!("GitHub's hourly rate limit for this PC is reached. Sign in with a GitHub token in Mods -> Store or try again later.");
        }
    }
    Ok(response)
}

fn glob_match(pattern: &str, text: &str) -> bool {
    fn inner(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) => inner(&p[1..], s) || (!s.is_empty() && inner(p, &s[1..])),
            (Some(&a), Some(&b)) if a.eq_ignore_ascii_case(&b) => inner(&p[1..], &s[1..]),
            _ => false,
        }
    }
    inner(pattern.as_bytes(), text.as_bytes())
}

fn is_unwanted_asset(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".sha256")
        || n.ends_with(".sig")
        || n.ends_with(".pdb")
        || n.ends_with(".txt")
        || n.ends_with(".tar.gz")
        || n.ends_with(".tar.xz")
        || n.ends_with(".exe")
        || n.contains("source")
        || n.contains("-src")
        || n.contains("linux")
}

fn pick_asset_from_release(
    spec: &BaseSpec,
    assets: &[serde_json::Value],
) -> Option<(String, String, u64)> {
    let entries: Vec<(String, String, u64)> = assets
        .iter()
        .filter_map(|a| {
            let name = a["name"].as_str()?.to_owned();
            let url = a["browser_download_url"].as_str()?.to_owned();
            let size = a["size"].as_u64().unwrap_or(0);
            (!is_unwanted_asset(&name)).then_some((name, url, size))
        })
        .collect();
    for pat in spec.assets {
        if let Some(hit) = entries.iter().find(|(name, _, _)| glob_match(pat, name)) {
            return Some(hit.clone());
        }
    }
    entries
        .into_iter()
        .find(|(name, _, _)| name.to_ascii_lowercase().ends_with(".zip"))
}

fn fetch_latest_release(
    client: &Client,
    spec: &BaseSpec,
    token: Option<&str>,
    cached: Option<&CachedRelease>,
) -> Result<CachedRelease> {
    // Query `/releases?per_page=5` so prereleases are inspected alongside stable releases.
    let url = format!("https://api.github.com/repos/{}/releases?per_page=5", spec.repo);
    let response = github_get(
        client,
        &url,
        token,
        cached.and_then(|c| c.etag.as_deref()),
        true,
    )?;
    if response.status() == StatusCode::NOT_MODIFIED {
        if let Some(prev) = cached {
            let mut updated = prev.clone();
            updated.fetched = now_secs();
            return Ok(updated);
        }
    }
    if !response.status().is_success() {
        bail!("GitHub returned {} for {}", response.status(), spec.repo);
    }
    let etag = response
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let list: Vec<serde_json::Value> =
        serde_json::from_reader(response).context("Reading GitHub releases JSON")?;
    for rel in &list {
        if rel["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(tag) = rel["tag_name"].as_str() else {
            continue;
        };
        let Some(assets) = rel["assets"].as_array() else {
            continue;
        };
        if spec.builtin {
            // VIbe's own updater only offers stable releases; match it.
            if rel["prerelease"].as_bool().unwrap_or(false) {
                continue;
            }
            return Ok(CachedRelease {
                version: tag.to_owned(),
                published: rel["published_at"].as_str().unwrap_or_default().to_owned(),
                asset_name: String::new(),
                asset_url: String::new(),
                asset_size: 0,
                etag,
                fetched: now_secs(),
            });
        }
        if let Some((asset_name, asset_url, asset_size)) = pick_asset_from_release(spec, assets) {
            return Ok(CachedRelease {
                version: tag.to_owned(),
                published: rel["published_at"].as_str().unwrap_or_default().to_owned(),
                asset_name,
                asset_url,
                asset_size,
                etag,
                fetched: now_secs(),
            });
        }
    }
    bail!("No compatible Windows x64 archive found in {} releases", spec.repo)
}

fn is_installed_on_disk(root: &Path, spec: &BaseSpec, manifest: &Manifest) -> Option<InstalledBase> {
    let entry = manifest.items.get(spec.id)?;
    let exe_path = base_dir(root, spec.id).join(&entry.exe);
    exe_path.is_file().then(|| entry.clone())
}

fn build_views(base: &Path, config: &Config) -> Vec<BaseView> {
    let root = process::runtime_dir(&config.paths.VIbe_exe).ok();
    let manifest = root.as_deref().map(load_manifest).unwrap_or_default();
    let cache = load_cache(base);
    let selected = config.launch.translation_base.trim();
    let active_id = if selected.is_empty() || find_spec(selected).is_none() {
        DEFAULT_BASE_ID
    } else {
        selected
    };

    BASES
        .iter()
        .map(|spec| {
            let cached = cache.items.get(spec.id);
            let (installed, installed_version, folder) = if spec.builtin {
                let present = config.paths.VIbe_exe.is_file();
                (
                    present,
                    present.then(|| format!("v{}", updater::CURRENT_VERSION)),
                    ".\\".to_owned(),
                )
            } else {
                let entry = root
                    .as_deref()
                    .and_then(|r| is_installed_on_disk(r, spec, &manifest));
                (
                    entry.is_some(),
                    entry.map(|e| e.version),
                    format!("bases\\{}\\", spec.id),
                )
            };
            let latest_version = cached.map(|c| c.version.clone());
            let published = cached
                .map(|c| c.published.clone())
                .filter(|s| !s.is_empty());
            let update_available = match (&installed_version, &latest_version) {
                // VIbe itself is offered only a newer release, as its updater does.
                (Some(have), Some(latest)) if spec.builtin => updater::is_newer(have, latest),
                (Some(have), Some(latest)) => {
                    have.trim_start_matches('v') != latest.trim_start_matches('v')
                }
                _ => false,
            };
            BaseView {
                id: spec.id.to_owned(),
                name: spec.name.to_owned(),
                author: spec.author.to_owned(),
                repo: spec.repo.to_owned(),
                badge: spec.badge.to_owned(),
                summary: spec.summary.to_owned(),
                builtin: spec.builtin,
                installed,
                active: active_id.eq_ignore_ascii_case(spec.id),
                installed_version,
                latest_version,
                published,
                update_available,
                folder,
            }
        })
        .collect()
}

pub fn list(base: &Path, config: &Config) -> Vec<BaseView> {
    build_views(base, config)
}

pub fn check_update(base: &Path, config: &Config, id: Option<&str>) -> Result<Vec<BaseView>> {
    let targets: Vec<&BaseSpec> = match id {
        Some(target) => {
            let spec = find_spec(target).with_context(|| format!("Unknown translation base: {target}"))?;
            vec![spec]
        }
        None => BASES.iter().collect(),
    };
    let client = http_client(Duration::from_secs(30))?;
    let token = crate::store::auth_token(base);
    let mut cache = load_cache(base);
    let mut last_err = None;
    let mut any_ok = false;

    for spec in targets {
        match fetch_latest_release(&client, spec, token.as_deref(), cache.items.get(spec.id)) {
            Ok(release) => {
                cache.items.insert(spec.id.to_owned(), release);
                any_ok = true;
            }
            Err(err) => {
                let text = format!("{err:#}");
                last_err = Some(err);
                if text.contains("rate limit") {
                    break;
                }
            }
        }
    }
    let _ = save_cache(base, &cache);
    if !any_ok {
        if let Some(err) = last_err {
            return Err(err);
        }
    }
    Ok(build_views(base, config))
}

fn emit_progress(app: &AppHandle, id: &str, stage: &str, bytes: u64, total: u64) {
    let _ = app.emit(
        "bases-progress",
        serde_json::json!({
            "id": id,
            "stage": stage,
            "bytes": bytes,
            "total": total,
        }),
    );
}

fn is_launcher_or_setup_exe(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("launcher") || n.contains("setup") || n.contains("installer") || n.contains("unins")
}

/// Inspect a zip archive and return `(runner_exe_index, runner_exe_name, shader_replace_entries)`.
/// Only extracts the runner `.exe` and `shader-replace/**` so each base stays isolated and shares
/// the launcher's verified runtimes (`D3D12/`, `SDL3.dll`, `dlss/`, `fsr/`, `xess/`, `streamline/`).
fn plan_archive_members(
    entries: &[(usize, String, u64)],
) -> Result<(usize, String, Vec<(usize, Vec<String>)>)> {
    let mut exe_candidates: Vec<(usize, String, u64)> = Vec::new();
    let mut shaders: Vec<(usize, Vec<String>)> = Vec::new();

    for (idx, raw_path, size) in entries {
        let parts: Vec<&str> = raw_path
            .split(['/', '\\'])
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            continue;
        }
        if parts.iter().any(|p| *p == "." || *p == ".." || !mods::safe_name(p)) {
            continue;
        }
        if let Some(sr_pos) = parts
            .iter()
            .position(|p| p.eq_ignore_ascii_case("shader-replace"))
        {
            if sr_pos + 1 < parts.len() {
                let rel: Vec<String> = parts[sr_pos + 1..].iter().map(|s| (*s).to_owned()).collect();
                shaders.push((*idx, rel));
            }
            continue;
        }
        // Top-level (or one wrapper folder deep) runner executable.
        if parts.len() <= 2 {
            let file_name = *parts.last().unwrap();
            if file_name.to_ascii_lowercase().ends_with(".exe")
                && !is_launcher_or_setup_exe(file_name)
            {
                exe_candidates.push((*idx, file_name.to_owned(), *size));
            }
        }
    }

    let (exe_idx, exe_name, _) = exe_candidates
        .into_iter()
        .max_by_key(|(_, _, size)| *size)
        .context("No runner executable found in the downloaded archive")?;

    Ok((exe_idx, exe_name, shaders))
}

pub fn install(app: &AppHandle, base: &Path, config: &Config, id: &str) -> Result<Vec<BaseView>> {
    let spec = find_spec(id).with_context(|| format!("Unknown translation base: {id}"))?;
    ensure!(
        !spec.builtin,
        "VIbe is the built-in base; update it from Downloads -> Updates."
    );
    let root = process::runtime_dir(&config.paths.VIbe_exe)
        .context("Select VIbe.exe in Settings -> Game & Paths first")?;
    let client = http_client(Duration::from_secs(300))?;
    let token = crate::store::auth_token(base);

    emit_progress(app, spec.id, "Checking latest release…", 0, 0);
    let mut cache = load_cache(base);
    let release = fetch_latest_release(&client, spec, token.as_deref(), cache.items.get(spec.id))?;
    cache.items.insert(spec.id.to_owned(), release.clone());
    let _ = save_cache(base, &cache);

    ensure!(
        !release.asset_url.is_empty(),
        "No downloadable archive found for {}",
        spec.name
    );

    // Download archive into a temporary file.
    let mut response = github_get(&client, &release.asset_url, token.as_deref(), None, false)?;
    ensure!(
        response.status().is_success(),
        "Download failed ({}) for {}",
        response.status(),
        release.asset_name
    );
    let total = response
        .content_length()
        .unwrap_or(release.asset_size);
    ensure!(
        total <= MAX_ARCHIVE_BYTES,
        "Archive {} exceeds maximum allowed size",
        release.asset_name
    );

    let mut temp = NamedTempFile::new_in(&root).context("Creating temporary download file")?;
    let mut downloaded: u64 = 0;
    let mut buf = [0u8; 64 * 1024];
    let stage = format!("Downloading {} ({})…", spec.name, release.version);
    emit_progress(app, spec.id, &stage, 0, total);
    loop {
        let n = response.read(&mut buf).context("Reading download stream")?;
        if n == 0 {
            break;
        }
        downloaded += n as u64;
        ensure!(
            downloaded <= MAX_ARCHIVE_BYTES,
            "Download exceeded size limit"
        );
        temp.write_all(&buf[..n]).context("Writing temporary archive")?;
        emit_progress(app, spec.id, &stage, downloaded, total);
    }
    temp.flush()?;

    // Plan extraction from the downloaded zip.
    emit_progress(app, spec.id, "Extracting runner and shader replacements…", 0, 0);
    let mut zip = ZipArchive::new(temp.reopen()?).context("Opening downloaded ZIP archive")?;
    ensure!(zip.len() <= MAX_ENTRIES, "Archive contains too many entries");

    let mut meta_entries = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        meta_entries.push((i, entry.name().to_owned(), entry.size()));
    }
    let (exe_idx, exe_name, shader_entries) = plan_archive_members(&meta_entries)?;

    // Stage into a fresh directory, then swap atomically into `bases/<id>/`.
    let bases_root = root.join("bases");
    fs::create_dir_all(&bases_root).context("Creating bases directory")?;
    let staging = bases_root.join(format!(".{}.staging", spec.id));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging).context("Creating staging directory")?;

    let mut total_written: u64 = 0;
    let extract_file = |zip: &mut ZipArchive<File>,
                        index: usize,
                        dest: &Path,
                        total_written: &mut u64|
     -> Result<()> {
        let mut entry = zip.by_index(index)?;
        ensure!(entry.size() <= MAX_ENTRY_BYTES, "Archive entry too large");
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(dest).with_context(|| format!("Creating {}", dest.display()))?;
        let mut copied: u64 = 0;
        let mut chunk = [0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            copied += n as u64;
            *total_written += n as u64;
            ensure!(
                copied <= MAX_ENTRY_BYTES && *total_written <= MAX_TOTAL_BYTES,
                "Extracted files exceeded size limit"
            );
            out.write_all(&chunk[..n])?;
        }
        Ok(())
    };

    let exe_dest = staging.join(&exe_name);
    extract_file(&mut zip, exe_idx, &exe_dest, &mut total_written)?;

    let shader_replace = if !shader_entries.is_empty() {
        let sr_root = staging.join("shader-replace");
        for (idx, rel) in &shader_entries {
            let dest = rel.iter().fold(sr_root.clone(), |p, part| p.join(part));
            extract_file(&mut zip, *idx, &dest, &mut total_written)?;
        }
        Some("shader-replace".to_owned())
    } else {
        None
    };

    let target_dir = base_dir(&root, spec.id);
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .with_context(|| format!("Replacing {}", target_dir.display()))?;
    }
    fs::rename(&staging, &target_dir)
        .with_context(|| format!("Installing into {}", target_dir.display()))?;

    let mut manifest = load_manifest(&root);
    manifest.items.insert(
        spec.id.to_owned(),
        InstalledBase {
            version: release.version,
            exe: exe_name,
            shader_replace,
            installed_at: now_secs(),
        },
    );
    save_manifest(&root, &manifest)?;
    emit_progress(app, spec.id, "Done", total, total);
    Ok(build_views(base, config))
}

pub fn remove(base: &Path, config: &Config, id: &str) -> Result<Vec<BaseView>> {
    let spec = find_spec(id).with_context(|| format!("Unknown translation base: {id}"))?;
    ensure!(!spec.builtin, "Cannot remove the built-in VIbe base.");
    let root = process::runtime_dir(&config.paths.VIbe_exe)
        .context("Select VIbe.exe in Settings -> Game & Paths first")?;
    let target_dir = base_dir(&root, spec.id);
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .with_context(|| format!("Removing {}", target_dir.display()))?;
    }
    let mut manifest = load_manifest(&root);
    manifest.items.remove(spec.id);
    save_manifest(&root, &manifest)?;
    Ok(build_views(base, config))
}

pub fn page_url(id: &str) -> Result<String> {
    let spec = find_spec(id).with_context(|| format!("Unknown translation base: {id}"))?;
    Ok(format!("https://github.com/{}", spec.repo))
}

/// Resolve the active Translation Base executable, env prefix (`VIbe_`),
/// isolated `shader-replace/` folder, and isolated shader `cache_dir` before launch.
pub fn resolve_active(config: &Config, root: &Path) -> Result<ResolvedBase> {
    let selected = config.launch.translation_base.trim();
    if selected.is_empty()
        || selected.eq_ignore_ascii_case(DEFAULT_BASE_ID)
        || find_spec(selected).is_none()
    {
        return Ok(ResolvedBase {
            id: DEFAULT_BASE_ID.to_owned(),
            name: "VIbe".to_owned(),
            exe: config.paths.VIbe_exe.clone(),
            env_prefix: "VIbe_",
            shader_replace: None,
            cache_dir: config.paths.cache_dir.clone(),
            isolated: false,
        });
    }
    let spec = find_spec(selected)
        .with_context(|| format!("Unknown translation base '{selected}'. Switch back to VIbe in Downloads."))?;
    let manifest = load_manifest(root);
    let installed = is_installed_on_disk(root, spec, &manifest).with_context(|| {
        format!(
            "{} is selected as the Translation Base but is not installed yet. Install it in Download manager -> Translation Base, or switch back to VIbe.",
            spec.name
        )
    })?;
    let dir = base_dir(root, spec.id);
    let exe = dir.join(&installed.exe);
    let shader_replace = installed
        .shader_replace
        .as_deref()
        .map(|rel| dir.join(rel))
        .filter(|p| p.is_dir());
    let cache_dir = config.paths.cache_dir.join("bases").join(spec.id);
    Ok(ResolvedBase {
        id: spec.id.to_owned(),
        name: spec.name.to_owned(),
        exe,
        env_prefix: spec.env_prefix,
        shader_replace,
        cache_dir,
        isolated: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_only_vibe_base() {
        assert_eq!(BASES.len(), 1);
        let mut ids = std::collections::HashSet::new();
        for b in BASES {
            assert!(ids.insert(b.id), "duplicate id {}", b.id);
            assert!(b.repo.contains('/'));
            assert_eq!(b.env_prefix, "VIbe_");
        }
        assert!(BASES[0].builtin && BASES[0].id == DEFAULT_BASE_ID);
    }

    #[test]
    fn builtin_row_offers_only_a_newer_vibe_release() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("VIbe.exe");
        fs::write(&exe, b"").unwrap();
        let mut config = Config::default();
        config.paths.VIbe_exe = exe;
        let current = format!("v{}", updater::CURRENT_VERSION);
        for (tag, offered) in [("v0.0.1", false), (current.as_str(), false), ("v999.0.0", true)] {
            let mut cache = ReleaseCache::default();
            cache.items.insert(
                DEFAULT_BASE_ID.to_owned(),
                CachedRelease {
                    version: tag.to_owned(),
                    published: String::new(),
                    asset_name: String::new(),
                    asset_url: String::new(),
                    asset_size: 0,
                    etag: None,
                    fetched: 0,
                },
            );
            save_cache(dir.path(), &cache).unwrap();
            let views = build_views(dir.path(), &config);
            let vibe = views.iter().find(|v| v.builtin).unwrap();
            assert_eq!(vibe.update_available, offered, "latest {tag}");
        }
    }

    #[test]
    fn archive_planner_picks_runner_exe_and_shaders_only() {
        let entries = vec![
            (0, "vibe-win64/VIbe-launcher.exe".to_owned(), 16_000_000),
            (1, "vibe-win64/VIbe.exe".to_owned(), 33_000_000),
            (2, "vibe-win64/SDL3.dll".to_owned(), 2_000_000),
            (3, "vibe-win64/shader-replace/abc.dxil".to_owned(), 4096),
            (4, "vibe-win64/shader-replace/sub/def.dxil".to_owned(), 2048),
        ];
        let (exe_idx, exe_name, shaders) = plan_archive_members(&entries).unwrap();
        assert_eq!(exe_idx, 1);
        assert_eq!(exe_name, "VIbe.exe");
        assert_eq!(shaders.len(), 2);
        assert_eq!(shaders[0].1, vec!["abc.dxil"]);
        assert_eq!(shaders[1].1, vec!["sub", "def.dxil"]);
    }
}
