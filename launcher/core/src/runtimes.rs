use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    StatusCode,
    blocking::Client,
    header::{CONTENT_RANGE, ETAG, IF_RANGE, RANGE},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::{AppHandle, Emitter};
use tempfile::NamedTempFile;
use zip::ZipArchive;

const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;
const MAX_MEMBER: u64 = 288 * 1024 * 1024;
const NR_DLL: &str = "nvngx_dlssnr.dll";

/// How long a download may stand still before it is tried again.
const STALL: Duration = Duration::from_secs(60);
/// Tries in a row that get nothing, and tries in all.
const MAX_STUCK: u32 = 4;
const MAX_ATTEMPTS: u32 = 30;
const RETRY_DELAY: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 1000 });

struct Member {
    name: &'static str,
    in_archive: &'static str,
    sha256: &'static str,
}

impl Member {
    const fn new(name: &'static str, in_archive: &'static str, sha256: &'static str) -> Self {
        Self {
            name,
            in_archive,
            sha256,
        }
    }
}

struct Package {
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    folder: &'static str,
    members: &'static [Member],
}

const PACKAGES: &[Package] = &[
    Package {
        id: "agility",
        title: "Direct3D 12 Agility SDK 1.620.2",
        detail: "Microsoft’s Direct3D 12 runtime.",
        folder: "D3D12",
        members: &[
            Member::new(
                "D3D12Core.dll",
                "build/native/bin/x64/D3D12Core.dll",
                "70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0",
            ),
            Member::new(
                "LICENSE.txt",
                "LICENSE.txt",
                "c30b054818f141f016901bbb6260069bed3bdb0ee30bbad52f389258ec1a50af",
            ),
        ],
    },
    Package {
        id: "sdl",
        title: "SDL3 3.4.20",
        detail: "Window and controller support.",
        folder: "",
        members: &[
            Member::new(
                "SDL3.dll",
                "SDL3.dll",
                "66844F10251CC1C10619ED5D8E4E3224F564900EE6D69BA87D63DE782ADDAE40",
            ),
            Member::new(
                "sdl3-license.txt",
                "LICENSE.txt",
                "1c040b8271b37e5076359f8fd54240e371114112924d2df81ef87c7d6a1dfdfd",
            ),
        ],
    },
    Package {
        id: "dlss",
        title: "NVIDIA DLSS 310.9.16",
        detail: "DLSS upscaling for GeForce RTX.",
        folder: "dlss",
        members: &[Member::new(
            "nvngx_dlss.dll",
            "",
            "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
        )],
    },
    Package {
        id: "dlss-rr",
        title: "NVIDIA DLSS Ray Reconstruction 310.9.16",
        detail: "Reduces noise in reflections and lighting on RTX cards.",
        folder: "dlss",
        members: &[Member::new(
            "nvngx_dlssd.dll",
            "",
            "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee",
        )],
    },
    #[cfg(windows)]
    Package {
        id: "dlss-nr",
        title: "DLSS 5 Neural Rendering 310.9.16 (RTX 50, NVIDIA-signed)",
        detail: "Experimental",
        folder: "dlss",
        members: &[Member::new(
            NR_DLL,
            "OptiScaler/streamline/nvngx_dlssnr.dll",
            "2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f",
        )],
    },
    #[cfg(windows)]
    Package {
        id: "dlss-nr-compat",
        title: "DLSS 5 Neural Rendering 310.9.16 (RTX 20/30/40, unsigned openNR)",
        detail: "Experimental",
        folder: "dlss-nr-compat",
        members: &[Member::new(
            NR_DLL,
            NR_DLL,
            "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed",
        )],
    },
    Package {
        id: "dlss-int8",
        title: "DLSS INT8 Accelerator 0.4.3-bugfix2",
        detail: "Speeds up DLSS on RTX 20 and 30 series cards.",
        folder: "dlss-int8",
        members: &[
            // Use a private name so Windows only loads the DLL when VIbe requests it.
            Member::new(
                "dlssg_sm86.dll",
                "version.dll",
                "898190fe1521027cd6b3a2a881a2558a993be7dbf9c94ec90c6128e36f634a56",
            ),
            Member::new(
                "dlssg_sm86/backend/sm86_backend.dll",
                "dlssg_sm86/backend/sm86_backend.dll",
                "2e73ff16db16cf75bd9aecfdbe918520c112db4595572602bab0be311e472fdb",
            ),
            Member::new(
                "dlssg_sm86/kernels/fg_kernels.dll",
                "dlssg_sm86/kernels/fg_kernels.dll",
                "1b98a185873edefbfac0fbc2874b1da85289b84c963d340f87c7cc5e7eaff7b3",
            ),
            Member::new(
                "dlssg_sm86/runtime/nvngx_dlssg.dll",
                "dlssg_sm86/runtime/nvngx_dlssg.dll",
                "cadee1aa6db3907babdc3285da2aebc4553d92b89c38ba3eae8abd8bba1bea72",
            ),
            Member::new(
                "dlssg_sm86/sr/nvngx_dlss.dll",
                "dlssg_sm86/sr/nvngx_dlss.dll",
                "858ccff96360c3098db9264cd6f13d04a027e09b6ce7ad5bbc297570e824b4f2",
            ),
            Member::new(
                "dlssg_sm86/sr/sr_kernels.dll",
                "dlssg_sm86/sr/sr_kernels.dll",
                "da77fb2ee39137145545511b68a179c85942b32615ddc615dcc4807a9c48801c",
            ),
            Member::new(
                "dlssg_sm86/rr/nvngx_dlssd.dll",
                "dlssg_sm86/rr/nvngx_dlssd.dll",
                "8be37e0da7a04852a84e45315f7d231ca59a3c3c71f6b4ea9680e883966b3cbf",
            ),
            Member::new(
                "dlssg_sm86/rr/rr_kernels.dll",
                "dlssg_sm86/rr/rr_kernels.dll",
                "66450c1e516c8341323adb95eb4b872b8165ee6bec0edc0c7919368c94d4cc7a",
            ),
            Member::new(
                "THIRD_PARTY_NOTICES.txt",
                "THIRD_PARTY_NOTICES.txt",
                "4963071aad4988b4b2323a35eb36ae0fbb23faba3d50be03cf0d85313f5206b9",
            ),
        ],
    },
    Package {
        id: "fsr",
        title: "AMD FidelityFX 2.4.0",
        detail: "FSR upscaling and 2× frame generation.",
        folder: "fsr",
        members: &[
            Member::new(
                "amd_fidelityfx_loader_dx12.dll",
                "",
                "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
            ),
            Member::new(
                "amd_fidelityfx_upscaler_dx12.dll",
                "",
                "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
            ),
            Member::new(
                "amd_fidelityfx_framegeneration_dx12.dll",
                "",
                "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
            ),
        ],
    },
    Package {
        id: "xess",
        title: "Intel XeSS 3.0.2",
        detail: "XeSS upscaling and frame generation.",
        folder: "xess",
        members: &[
            Member::new(
                "libxess.dll",
                "bin/libxess.dll",
                "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7",
            ),
            Member::new(
                "libxess_fg.dll",
                "bin/libxess_fg.dll",
                "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27",
            ),
            Member::new(
                "libxell.dll",
                "bin/libxell.dll",
                "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7",
            ),
            Member::new(
                "LICENSE.txt",
                "LICENSE.txt",
                "784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df",
            ),
        ],
    },
    Package {
        id: "streamline",
        title: "NVIDIA Streamline 2.14.16",
        detail: "DLSS frame generation and NVIDIA Reflex.",
        folder: "streamline",
        members: &[
            Member::new(
                "sl.interposer.dll",
                "bin/x64/sl.interposer.dll",
                "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf",
            ),
            Member::new(
                "sl.common.dll",
                "bin/x64/sl.common.dll",
                "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75",
            ),
            Member::new(
                "sl.dlss_g.dll",
                "bin/x64/sl.dlss_g.dll",
                "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f",
            ),
            Member::new(
                "sl.reflex.dll",
                "bin/x64/sl.reflex.dll",
                "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122",
            ),
            Member::new(
                "sl.pcl.dll",
                "bin/x64/sl.pcl.dll",
                "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770",
            ),
            Member::new(
                "nvngx_dlssg.dll",
                "bin/x64/nvngx_dlssg.dll",
                "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
            ),
        ],
    },
    Package {
        id: "mfg",
        title: "Universal MFG-Unlocker 1.7.3",
        detail: "Enables DLSS frame generation on RTX 20, 30 and 40 series cards.",
        folder: "mfg",
        members: &[Member::new(
            "MFGUnlocker.dll",
            "MFGUnlocker.dll",
            "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c",
        )],
    },
];

/// The download addresses this launcher was built with.
const BUILT_IN_LINKS: &str = include_str!("../runtime-sources.json");
/// The same file as it is now, so that a moved download needs no new launcher:
/// on GitHub, or on the mirror when GitHub does not answer.
const LINKS_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/Temerarious/VIbe/main/launcher/core/runtime-sources.json",
    "https://git.gtahub.st/Temerarious/VIbe/raw/branch/main/launcher/core/runtime-sources.json",
];
const LINKS_MAX: u64 = 256 * 1024;
const LINKS_AGE: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Default, Deserialize)]
struct Links {
    page: String,
    sources: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct LinkList {
    runtimes: BTreeMap<String, Links>,
}

/// The current list, when it was asked for, or `None` in it if it could not be read.
static CURRENT_LINKS: Mutex<Option<(Instant, Option<LinkList>)>> = Mutex::new(None);

/// An address that is safe to fetch and to hand to the browser.
fn safe_link(url: &str) -> bool {
    url.strip_prefix("https://").is_some_and(|rest| !rest.is_empty())
        && url.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/:?=&%+".contains(c))
}

fn built_in_links() -> LinkList {
    serde_json::from_str(BUILT_IN_LINKS).expect("runtime-sources.json is valid")
}

fn fetch_links(client: &Client, url: &str) -> Option<LinkList> {
    let response = client.get(url).timeout(Duration::from_secs(8)).send().ok()?;
    let response = response.error_for_status().ok()?;
    let mut text = String::new();
    response.take(LINKS_MAX).read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

fn first_links(client: &Client, urls: &[&str]) -> Option<LinkList> {
    urls.iter().find_map(|url| fetch_links(client, url))
}

/// A runtime's page and addresses: the current list's first, then any
/// others this launcher was built with.
fn merge_links(current: Option<&LinkList>, id: &str) -> Links {
    let mut links = Links::default();
    let built_in = built_in_links();
    for list in current.into_iter().chain([&built_in]) {
        let Some(found) = list.runtimes.get(id) else { continue };
        if links.page.is_empty() && safe_link(&found.page) {
            links.page.clone_from(&found.page);
        }
        for source in found.sources.iter().filter(|source| safe_link(source)) {
            if !links.sources.contains(source) {
                links.sources.push(source.clone());
            }
        }
    }
    links
}

fn current_links(client: &Client, id: &str) -> Links {
    let mut cache = CURRENT_LINKS.lock().unwrap_or_else(|e| e.into_inner());
    if cache.as_ref().is_none_or(|(asked, _)| asked.elapsed() > LINKS_AGE) {
        *cache = Some((Instant::now(), first_links(client, &LINKS_URLS)));
    }
    merge_links(cache.as_ref().and_then(|(_, list)| list.as_ref()), id)
}

/// The project page of a runtime, for the browser.
pub fn page(id: &str) -> Result<String> {
    lookup(id)?;
    let cache = CURRENT_LINKS.lock().unwrap_or_else(|e| e.into_inner());
    let links = merge_links(cache.as_ref().and_then(|(_, list)| list.as_ref()), id);
    ensure!(!links.page.is_empty(), "Unknown link");
    Ok(links.page)
}

fn is_archive(url: &str) -> bool {
    let path = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    path.ends_with(".zip") || path.ends_with(".nupkg")
}

#[derive(Clone, Copy, PartialEq, Serialize)]
enum State {
    Verified,
    Installed,
    Missing,
}

#[derive(Serialize)]
pub struct Status {
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    folder: &'static str,
    status: State,
    missing: Vec<&'static str>,
    mismatched: Vec<&'static str>,
}

#[derive(Clone, Serialize)]
struct Progress<'a> {
    id: &'static str,
    message: &'a str,
    bytes: u64,
    total: Option<u64>,
}

fn progress(app: &AppHandle, package: &Package, message: &str, bytes: u64, total: Option<u64>) {
    let _ = app.emit(
        "runtime-progress",
        Progress {
            id: package.id,
            message,
            bytes,
            total,
        },
    );
}

fn hash(source: impl Read) -> Result<String> {
    hash_limited(source, MAX_DOWNLOAD)
}

fn hash_limited(source: impl Read, limit: u64) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut source.take(limit + 1), &mut hash).and_then(|bytes| {
        if bytes > limit {
            Err(std::io::Error::other("File exceeds the download limit"))
        } else {
            Ok(bytes)
        }
    })?;
    Ok(format!("{:x}", hash.finalize()))
}

fn verify(actual: &str, expected: &str, file: &str) -> Result<()> {
    ensure!(
        actual.eq_ignore_ascii_case(expected),
        "SHA-256 mismatch for {file}. Expected {expected}, received {actual}"
    );
    Ok(())
}

fn status(root: &Path, package: &Package) -> Status {
    let dir = root.join(package.folder);
    let mut missing = Vec::new();
    let mut mismatched = Vec::new();
    for member in package.members {
        let file = dir.join(member.name);
        if !file.is_file() {
            missing.push(member.name);
        } else if !File::open(file)
            .ok()
            .and_then(|file| hash(file).ok())
            .is_some_and(|actual| actual.eq_ignore_ascii_case(member.sha256))
        {
            mismatched.push(member.name);
        }
    }
    let status = if !missing.is_empty() {
        State::Missing
    } else if !mismatched.is_empty() {
        State::Installed
    } else {
        State::Verified
    };
    Status {
        id: package.id,
        title: package.title,
        detail: package.detail,
        folder: package.folder,
        status,
        missing,
        mismatched,
    }
}

pub fn list(root: Option<&Path>) -> Vec<Status> {
    PACKAGES
        .iter()
        .map(|package| {
            if let Some(root) = root {
                status(root, package)
            } else {
                Status {
                    id: package.id,
                    title: package.title,
                    detail: package.detail,
                    folder: package.folder,
                    status: State::Missing,
                    missing: package.members.iter().map(|file| file.name).collect(),
                    mismatched: Vec::new(),
                }
            }
        })
        .collect()
}

// reqwest's outer display often contains only the URL. Classify the causes
// without sending network details or URL parameters to the UI (#819).
fn transfer_problem(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = Some(error);
    let mut connection = false;
    while let Some(err) = cause {
        if let Some(request) = err.downcast_ref::<reqwest::Error>() {
            if let Some(code) = request.status() {
                return format!("HTTP error {}.", code.as_u16());
            }
            if request.is_timeout() {
                return "Connection timed out.".into();
            }
            connection |= request.is_connect();
        } else {
            let text = err.to_string().to_ascii_lowercase();
            if text.contains("certificate") || text.contains("unknownissuer") {
                return "Certificate verification failed.".into();
            }
            if text.contains("dns") || text.contains("failed to lookup address") {
                return "DNS lookup failed.".into();
            }
            if err.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::TimedOut) {
                return "Connection timed out.".into();
            }
        }
        cause = err.source();
    }
    if connection { "Connection failed." } else { "Network request failed." }.into()
}

/// Why a download stopped.
#[derive(Debug)]
enum Stop {
    /// The connection failed or dropped: worth another try.
    Retry(String),
    /// The address no longer has the file.
    Gone,
    /// This address will not do, for the reason given.
    Failed(String),
    /// Something on this PC, such as a full disk: no other address helps.
    Local(anyhow::Error),
}

impl From<std::io::Error> for Stop {
    fn from(error: std::io::Error) -> Self {
        Self::Local(error.into())
    }
}

/// What has arrived of a file, so that a dropped download can go on from there.
#[derive(Default)]
struct Partial {
    bytes: u64,
    total: Option<u64>,
    etag: Option<String>,
}

/// One connection's worth of `url`, added to what `file` already holds.
fn transfer(
    app: &AppHandle,
    client: &Client,
    package: &Package,
    url: &str,
    name: &str,
    file: &mut NamedTempFile,
    partial: &mut Partial,
) -> Result<(), Stop> {
    let problem = |error: &(dyn std::error::Error + 'static)| {
        let reason = transfer_problem(error);
        if reason.starts_with("Certificate") {
            Stop::Failed(could_not_download(package, &reason))
        } else {
            Stop::Retry(reason)
        }
    };
    let mut request = client.get(url);
    if partial.bytes > 0 {
        request = request.header(RANGE, format!("bytes={}-", partial.bytes));
        if let Some(etag) = &partial.etag {
            request = request.header(IF_RANGE, etag);
        }
    }
    let mut response = request.send().map_err(|error| problem(&error))?;
    let status = response.status();
    let header = |name| response.headers().get(name).and_then(|value| value.to_str().ok());
    let resumed = partial.bytes > 0
        && status == StatusCode::PARTIAL_CONTENT
        && header(CONTENT_RANGE)
            .is_some_and(|range| range.starts_with(&format!("bytes {}-", partial.bytes)));
    if !resumed {
        // Not the rest of the file: start it again.
        let etag = header(ETAG).filter(|etag| !etag.starts_with("W/")).map(str::to_owned);
        let asked = partial.bytes > 0;
        *partial = Partial { etag, ..Partial::default() };
        file.as_file().set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        match status {
            StatusCode::NOT_FOUND | StatusCode::GONE | StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS => {
                return Err(Stop::Gone);
            }
            StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE if asked => {
                return Err(Stop::Retry("Network request failed.".into()));
            }
            StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS => {
                return Err(Stop::Retry(format!("HTTP error {}.", status.as_u16())));
            }
            _ if status.is_server_error() => {
                return Err(Stop::Retry(format!("HTTP error {}.", status.as_u16())));
            }
            _ if !status.is_success() => {
                let reason = format!("HTTP error {}.", status.as_u16());
                return Err(Stop::Failed(could_not_download(package, &reason)));
            }
            _ => {}
        }
    }
    partial.total = response.content_length().map(|rest| partial.bytes + rest);
    let too_large = || Stop::Failed(format!("{name} exceeds the download size limit"));
    if partial.total.is_some_and(|bytes| bytes > MAX_DOWNLOAD) {
        return Err(too_large());
    }
    let mut buffer = vec![0u8; 128 * 1024];
    let mut last = Instant::now();
    progress(app, package, name, partial.bytes, partial.total);
    loop {
        let read = response.read(&mut buffer).map_err(|error| problem(&error))?;
        if read == 0 {
            break;
        }
        if partial.bytes + read as u64 > MAX_DOWNLOAD {
            return Err(too_large());
        }
        file.write_all(&buffer[..read])?;
        partial.bytes += read as u64;
        if last.elapsed() >= Duration::from_millis(100) {
            progress(app, package, name, partial.bytes, partial.total);
            last = Instant::now();
        }
    }
    if partial.total.is_some_and(|total| partial.bytes < total) {
        return Err(Stop::Retry("Connection failed.".into()));
    }
    progress(app, package, name, partial.bytes, partial.total);
    Ok(())
}

fn could_not_download(package: &Package, reason: &str) -> String {
    format!("Could not download {}. {reason}", package.title)
}

/// Downloads `url`, going on where it stopped when the connection drops.
fn download(
    app: &AppHandle,
    client: &Client,
    package: &Package,
    dir: &Path,
    url: &str,
    name: &str,
) -> Result<NamedTempFile, Stop> {
    let mut file = NamedTempFile::new_in(dir)?;
    let mut partial = Partial::default();
    let mut stuck = 0;
    for attempt in 1.. {
        let before = partial.bytes;
        let reason = match transfer(app, client, package, url, name, &mut file, &mut partial) {
            Ok(()) => break,
            Err(Stop::Retry(reason)) => reason,
            Err(stop) => return Err(stop),
        };
        // Any headway earns more tries, up to a limit for a server that
        // keeps dropping the same file.
        stuck = if partial.bytes > before { 0 } else { stuck + 1 };
        if stuck >= MAX_STUCK || attempt >= MAX_ATTEMPTS {
            return Err(Stop::Failed(could_not_download(package, &reason)));
        }
        progress(app, package, "Connection lost. Retrying…", partial.bytes, partial.total);
        std::thread::sleep(RETRY_DELAY * 2u32.pow(stuck));
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

fn stage(mut source: impl Read, parent: &Path, member: &Member) -> Result<NamedTempFile> {
    // Stage on the runtime filesystem so persisting into a subdirectory is atomic.
    let mut output = NamedTempFile::new_in(parent)?;
    let bytes = std::io::copy(&mut source.by_ref().take(MAX_MEMBER + 1), &mut output)?;
    ensure!(
        bytes <= MAX_MEMBER,
        "{} exceeds the file size limit",
        member.name
    );
    output.seek(SeekFrom::Start(0))?;
    verify(&hash_limited(&mut output, MAX_MEMBER)?, member.sha256, member.name)?;
    output.as_file().sync_all()?;
    Ok(output)
}

type Staged<'a> = Vec<(&'a Member, NamedTempFile)>;

/// Takes `members` out of an archive. A file is recognised by its checksum,
/// under its usual path first and then by name, so that another archive with
/// the same files will do.
fn extract<'a>(archive: impl Read + Seek, parent: &Path, members: &[&'a Member]) -> Result<Staged<'a>> {
    fn base(path: &str) -> &str {
        path.rsplit(['/', '\\']).next().unwrap_or(path)
    }
    let mut archive = ZipArchive::new(archive).context("Opening the runtime archive")?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        names.push(archive.by_index_raw(index)?.name().to_owned());
    }
    members
        .iter()
        .map(|&member| {
            let named = |name: &str| {
                let name = base(name);
                !name.is_empty()
                    && (name.eq_ignore_ascii_case(base(member.in_archive))
                        || name.eq_ignore_ascii_case(base(member.name)))
            };
            let usual = names.iter().position(|name| name == member.in_archive);
            let others = (0..names.len()).filter(|&i| Some(i) != usual && named(&names[i]));
            let mut problem = anyhow::anyhow!("{} is not in the runtime archive", member.name);
            for index in usual.into_iter().chain(others) {
                match stage(archive.by_index(index)?, parent, member) {
                    Ok(file) => return Ok((member, file)),
                    Err(error) => problem = error,
                }
            }
            Err(problem)
        })
        .collect()
}

fn commit(dir: &Path, staged: Staged<'_>) -> Result<()> {
    for (member, file) in staged {
        let destination = dir.join(member.name);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        file.persist(&destination)
            .with_context(|| format!("Installing {}", destination.display()))?;
    }
    Ok(())
}

fn lookup(id: &str) -> Result<&'static Package> {
    PACKAGES
        .iter()
        .find(|package| package.id == id)
        .context("Unknown runtime package")
}

/// The wanted files of a runtime from one address, checked but not yet in place.
fn fetch<'a>(
    app: &AppHandle,
    client: &Client,
    package: &Package,
    dir: &Path,
    source: &str,
    wanted: &[&'a Member],
) -> Result<Staged<'a>, Stop> {
    let unusable = |error: anyhow::Error| Stop::Failed(format!("{error:#}"));
    if is_archive(source) {
        let file = download(app, client, package, dir, source, "Downloading official archive")?;
        progress(app, package, "Verifying archive files", 0, None);
        return extract(file, dir, wanted).map_err(unusable);
    }
    wanted
        .iter()
        .map(|&member| {
            let url = format!("{}/{}", source.trim_end_matches('/'), member.name);
            let file = download(app, client, package, dir, &url, member.name)?;
            Ok((member, stage(file, dir, member).map_err(unusable)?))
        })
        .collect()
}

fn install_from(
    app: &AppHandle,
    client: &Client,
    root: &Path,
    package: &Package,
    sources: &[String],
) -> Result<()> {
    let current = status(root, package);
    let wanted: Vec<_> = package
        .members
        .iter()
        .filter(|m| current.missing.contains(&m.name) || current.mismatched.contains(&m.name))
        .collect();
    let dir = root.join(package.folder);
    fs::create_dir_all(&dir)?;
    let mut problem = None;
    for (index, source) in sources.iter().enumerate() {
        if index > 0 {
            progress(app, package, "Trying another source…", 0, None);
        }
        match fetch(app, client, package, &dir, source, &wanted) {
            Ok(staged) => {
                progress(app, package, "Installing verified files", 0, None);
                return commit(&dir, staged);
            }
            Err(Stop::Local(error)) => return Err(error),
            Err(Stop::Gone) => {}
            Err(Stop::Failed(reason) | Stop::Retry(reason)) => {
                problem.get_or_insert(reason);
            }
        }
    }
    // The launcher offers the project page and Import for this message
    // (runtimeUnavailable in src/main.ts).
    bail!(problem.unwrap_or_else(|| format!(
        "{} is no longer available online. Open its project page, or import a copy you already have.",
        package.title
    )))
}

pub fn install(app: &AppHandle, root: &Path, id: Option<&str>) -> Result<()> {
    let client = client(true)?;
    let install_one = |package: &Package| {
        progress(app, package, "Preparing…", 0, None);
        install_from(app, &client, root, package, &current_links(&client, package.id).sources)
    };
    if let Some(id) = id {
        let package = lookup(id)?;
        if status(root, package).status != State::Verified {
            install_one(package)?;
        }
        return Ok(());
    }
    let mut errors = Vec::new();
    for package in PACKAGES {
        if status(root, package).status == State::Missing
            && let Err(error) = install_one(package)
        {
            errors.push(format!("{}: {error:#}", package.title));
        }
    }
    ensure!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}

/// `https_only` is off only for the tests' own server.
fn client(https_only: bool) -> Result<Client> {
    Ok(Client::builder()
        .https_only(https_only)
        .connect_timeout(Duration::from_secs(15))
        // The longest silence, not the whole download's time.
        .timeout(STALL)
        .user_agent("VIbe Launcher/0.1")
        .build()?)
}

pub fn import(app: &AppHandle, root: &Path, id: &str, files: &[PathBuf]) -> Result<()> {
    let package = lookup(id)?;
    let dir = root.join(package.folder);
    ensure!(!files.is_empty(), "Choose at least one runtime file");
    fs::create_dir_all(&dir)?;
    let mut staged = Vec::new();
    for file in files {
        let display = file
            .file_name()
            .context("Missing file name")?
            .to_string_lossy();
        progress(app, package, &format!("Verifying {display}"), 0, None);
        let mut source = File::open(file).with_context(|| format!("Opening {}", file.display()))?;
        let actual = hash(&mut source)?;
        source.seek(SeekFrom::Start(0))?;
        if let Some(member) = package
            .members
            .iter()
            .find(|member| actual.eq_ignore_ascii_case(member.sha256))
        {
            staged.push((member, stage(source, &dir, member)?));
        } else {
            let members: Vec<_> = package.members.iter().collect();
            staged.extend(extract(source, &dir, &members).with_context(|| {
                format!("SHA-256 mismatch: {display} does not match a file for {}", package.title)
            })?);
        }
    }
    commit(&dir, staged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_errors_show_a_stable_reason_without_network_details() {
        use std::io::{Error, ErrorKind};
        let tls = Error::other(Error::other("invalid peer certificate: UnknownIssuer"));
        assert_eq!(transfer_problem(&tls), "Certificate verification failed.");
        assert_eq!(transfer_problem(&Error::other("DNS error for private-host")), "DNS lookup failed.");
        assert_eq!(transfer_problem(&Error::from(ErrorKind::TimedOut)), "Connection timed out.");
        assert_eq!(transfer_problem(&Error::other("transport details")), "Network request failed.");
    }

    #[test]
    fn sdl_license_matches_get_runtimes_layout() {
        let temp = tempfile::tempdir().unwrap();
        let sdl = lookup("sdl").unwrap();
        let license = sdl
            .members
            .iter()
            .find(|m| m.in_archive == "LICENSE.txt")
            .unwrap();
        assert_eq!(license.name, "sdl3-license.txt");

        fs::write(temp.path().join("SDL3.dll"), b"placeholder").unwrap();
        fs::write(temp.path().join("LICENSE.txt"), b"unrelated").unwrap();
        assert_eq!(status(temp.path(), sdl).missing, ["sdl3-license.txt"]);
        fs::write(temp.path().join("sdl3-license.txt"), b"placeholder").unwrap();
        let installed = status(temp.path(), sdl);
        assert!(installed.missing.is_empty());
        assert!(installed.mismatched.contains(&"sdl3-license.txt"));
    }

    #[test]
    fn commit_creates_nested_runtime_directories() {
        let temp = tempfile::tempdir().unwrap();
        let member = Member::new(
            "dlssg_sm86/backend/sample.dll",
            "",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        );
        let staged = stage(&b"abc"[..], temp.path(), &member).unwrap();
        commit(temp.path(), vec![(&member, staged)]).unwrap();
        assert_eq!(
            fs::read(temp.path().join(member.name)).unwrap().as_slice(),
            b"abc"
        );
    }

    #[test]
    fn invalid_runtime_file_never_replaces_an_installed_file() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path().join("sample.dll");
        fs::write(&old, "original").unwrap();
        let member = Member::new(
            "sample.dll",
            "",
            "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
        );
        assert!(stage("modified".as_bytes(), temp.path(), &member).is_err());
        assert_eq!(fs::read_to_string(old).unwrap(), "original");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    /// Answers each connection in turn with the next of `replies`: the raw
    /// response, after which the connection closes. Returns the address and
    /// the requests it got.
    fn serve(replies: Vec<Vec<u8>>) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let requests = std::sync::Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        std::thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                    request.push(byte[0]);
                }
                seen.lock().unwrap().push(String::from_utf8(request).unwrap().to_ascii_lowercase());
                stream.write_all(&reply).unwrap();
            }
        });
        (address, requests)
    }

    fn reply(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
        let mut reply = format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n\r\n").into_bytes();
        reply.extend_from_slice(body);
        reply
    }

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// `version.dll` in its own archive, holding `abc`.
    const SAMPLE: Package = Package {
        id: "sample",
        title: "Sample 1.0",
        detail: "",
        folder: "sample",
        members: &[Member::new(
            "sample.dll",
            "version.dll",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )],
    };

    fn install_sample(root: &Path, sources: &[String]) -> (Result<()>, Vec<String>) {
        let messages = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = messages.clone();
        let app = AppHandle::new(move |event| {
            log.lock().unwrap().push(event.payload["message"].as_str().unwrap().to_owned());
        });
        let result = install_from(&app, &client(false).unwrap(), root, &SAMPLE, sources);
        let messages = messages.lock().unwrap().clone();
        (result, messages)
    }

    #[test]
    fn a_dropped_download_goes_on_where_it_stopped() {
        let temp = tempfile::tempdir().unwrap();
        let zip = archive(&[("version.dll", b"abc")]);
        let (first, rest) = zip.split_at(40);
        let (address, requests) = serve(vec![
            reply("200 OK", &format!("ETag: \"one\"\r\nContent-Length: {}", zip.len()), first),
            reply("503 Service Unavailable", "Content-Length: 0", b""),
            reply("200 OK", &format!("ETag: \"one\"\r\nContent-Length: {}", zip.len()), first),
            reply(
                "206 Partial Content",
                &format!("Content-Range: bytes 40-{}/{}\r\nContent-Length: {}", zip.len() - 1, zip.len(), rest.len()),
                rest,
            ),
        ]);
        let (result, messages) = install_sample(temp.path(), &[format!("{address}/a.zip")]);
        result.unwrap();
        assert_eq!(fs::read(temp.path().join("sample/sample.dll")).unwrap(), b"abc");
        assert!(messages.iter().any(|m| m == "Connection lost. Retrying…"));
        let requests = requests.lock().unwrap();
        assert!(!requests[0].contains("range:"));
        for request in [&requests[1], &requests[3]] {
            assert!(request.contains("range: bytes=40-") && request.contains("if-range: \"one\""), "{request}");
        }
    }

    #[test]
    fn a_missing_download_falls_back_to_another_archive_with_the_same_file() {
        let temp = tempfile::tempdir().unwrap();
        let (gone, _) = serve(vec![reply("404 Not Found", "Content-Length: 0", b"")]);
        // The usual path holds something else here; the checksum finds the file.
        let zip = archive(&[("version.dll", b"other"), ("deep/Sample.dll", b"abc")]);
        let (backup, _) = serve(vec![reply("200 OK", &format!("Content-Length: {}", zip.len()), &zip)]);
        let sources = [format!("{gone}/a.zip"), format!("{backup}/b.zip?x=1")];
        let (result, messages) = install_sample(temp.path(), &sources);
        result.unwrap();
        assert_eq!(fs::read(temp.path().join("sample/sample.dll")).unwrap(), b"abc");
        assert!(messages.iter().any(|m| m == "Trying another source…"));
    }

    #[test]
    fn a_wrong_file_is_never_installed_and_a_missing_one_is_named() {
        let temp = tempfile::tempdir().unwrap();
        let zip = archive(&[("version.dll", b"changed")]);
        let (wrong, _) = serve(vec![reply("200 OK", &format!("Content-Length: {}", zip.len()), &zip)]);
        let (gone, _) = serve(vec![reply("404 Not Found", "Content-Length: 0", b"")]);
        let sources = [format!("{gone}/a.zip"), format!("{wrong}/b.zip")];
        let error = install_sample(temp.path(), &sources).0.unwrap_err().to_string();
        assert!(error.starts_with("SHA-256 mismatch for sample.dll."), "{error}");

        let (gone, _) = serve(vec![reply("404 Not Found", "Content-Length: 0", b"")]);
        let error = install_sample(temp.path(), &[gone]).0.unwrap_err().to_string();
        assert_eq!(
            error,
            "Sample 1.0 is no longer available online. Open its project page, or import a copy you already have."
        );
        // Neither attempt left anything behind.
        assert_eq!(fs::read_dir(temp.path().join("sample")).unwrap().count(), 0);
    }

    #[test]
    fn a_server_that_stays_down_ends_with_its_reason() {
        let temp = tempfile::tempdir().unwrap();
        let down = || reply("503 Service Unavailable", "Content-Length: 0", b"");
        let (address, requests) = serve((0..MAX_STUCK).map(|_| down()).collect());
        let error = install_sample(temp.path(), &[address]).0.unwrap_err().to_string();
        assert_eq!(error, "Could not download Sample 1.0. HTTP error 503.");
        assert_eq!(requests.lock().unwrap().len(), MAX_STUCK as usize);
    }

    #[test]
    fn every_runtime_has_a_page_and_a_source() {
        let list = built_in_links();
        for package in PACKAGES {
            let links = &list.runtimes[package.id];
            assert!(safe_link(&links.page), "{}", package.id);
            assert!(!links.sources.is_empty() && links.sources.iter().all(|url| safe_link(url)), "{}", package.id);
            assert_eq!(page(package.id).unwrap(), links.page);
        }
        #[cfg(windows)]
        assert_eq!(list.runtimes.len(), PACKAGES.len());
        assert!(page("unknown").is_err());
    }

    #[test]
    fn the_current_list_comes_first_and_only_adds_safe_addresses() {
        let current = r#"{"runtimes":{"sdl":{"page":"file:///C:/x.exe",
            "sources":["https://example.com/new.zip","http://example.com/plain.zip","https://example.com/a b.zip"]}}}"#;
        let (address, _) = serve(vec![reply("200 OK", &format!("Content-Length: {}", current.len()), current.as_bytes())]);
        let list = fetch_links(&client(false).unwrap(), &address);
        let built_in = &built_in_links().runtimes["sdl"];
        let links = merge_links(list.as_ref(), "sdl");
        assert_eq!(links.page, built_in.page);
        assert_eq!(links.sources, [&["https://example.com/new.zip".to_owned()], &built_in.sources[..]].concat());
        // The second address when the first has nothing usable.
        let (down, _) = serve(vec![reply("503 Service Unavailable", "Content-Length: 0", b"")]);
        let (up, _) = serve(vec![reply("200 OK", &format!("Content-Length: {}", current.len()), current.as_bytes())]);
        assert!(first_links(&client(false).unwrap(), &[&down, &up]).is_some());
        // Without a readable list, the launcher's own.
        let (address, _) = serve(vec![reply("200 OK", "Content-Length: 4", b"oops")]);
        assert!(fetch_links(&client(false).unwrap(), &address).is_none());
        assert_eq!(merge_links(None, "sdl").sources, built_in.sources);
    }

    /// Downloads every runtime from each of its addresses: over 2 GB. Run by
    /// .github/workflows/runtime-links.yml each week.
    #[test]
    #[ignore = "downloads every runtime"]
    fn every_source_delivers_its_runtime() {
        let list = built_in_links();
        let mut jobs: BTreeMap<&str, Vec<&Package>> = BTreeMap::new();
        for package in PACKAGES {
            for source in &list.runtimes[package.id].sources {
                jobs.entry(source).or_default().push(package);
            }
        }
        let client = client(true).unwrap();
        let app = AppHandle::new(|_| {});
        let failed: Vec<String> = std::thread::scope(|scope| {
            let threads: Vec<_> = jobs
                .iter()
                .map(|(source, packages)| {
                    let (client, app) = (&client, &app);
                    scope.spawn(move || {
                        let temp = tempfile::tempdir().unwrap();
                        let wanted: Vec<_> = packages.iter().flat_map(|p| p.members).collect();
                        let ids = packages.iter().map(|p| p.id).collect::<Vec<_>>().join(", ");
                        match fetch(app, client, packages[0], temp.path(), source, &wanted) {
                            Ok(files) => {
                                println!("ok: {ids}: {} files from {source}", files.len());
                                None
                            }
                            Err(stop) => Some(format!("{ids}: {source}: {stop:?}")),
                        }
                    })
                })
                .collect();
            threads.into_iter().filter_map(|thread| thread.join().unwrap()).collect()
        });
        assert!(failed.is_empty(), "\n{}", failed.join("\n"));
    }
}
