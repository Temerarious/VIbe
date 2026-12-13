//! The title's graphics and display settings: where their values live while
//! it runs (`VIbe_SETTINGS_PROBE=1`), and a way to set one for a test
//! (`VIbe_TITLE_POKE`). Both off without their variables.
//!
//! What the image holds (build [`BUILD`], offsets are RVAs):
//!
//! - A table of setting descriptors in its data, about +0x6C57400 to
//!   +0x6C5A400. Each holds the setting's id, the Jenkins one-at-a-time hash
//!   of its name (`graphicsAsyncCompute`, `graphicsOutputAdapter`,
//!   `rtDirectionalShadows`, ...: [`SETTINGS`]), with two more hashes and a
//!   few small numbers. Every descriptor is read only through a lookup
//!   function of its own type (a "has field" / "get field" / "field count"
//!   record), with field keys that are numbered at start-up; no code names a
//!   setting by its id. So where the values the title uses are kept is not
//!   in the file: it is looked for while the title runs.
//! - A few of the lookups hand out slots in the zero-filled data instead of
//!   the descriptor, one byte or dword a setting (+0x98D5600 to +0x98D5700).
//!
//! The probe, at 20 s, 1, 2, 4 and 8 minutes:
//!
//! - the descriptor table against its stock bytes (read before the title
//!   ran): every dword the title changed;
//! - the slots: every one that is not zero, and every change;
//! - the process's committed, readable and writable private memory (not
//!   images, not write-combined or uncached memory) for the ids. A random
//!   dword matches one of the ids about once in 140 million, so a lone hit
//!   says little: hits are grouped, and a group of three or more different
//!   ids within 4 KiB is reported as a cluster with the bytes around each id.
//!   A store of the settings keyed by their ids would show as one.
//!
//! The scan reads through `ReadProcessMemory` on this process, so memory
//! freed while it reads is a short read, not a fault. It runs on a thread of
//! the lowest priority; a scan of the title's memory takes a few seconds of
//! one core.
//!
//! `VIbe_TITLE_POKE`, entries separated by commas, each
//! `<where>[+<offset>][@<address>]=<value>[:u8|:u16|:u32]` (u32 if not said):
//!
//! - `rva:<hex>`: a place in the image's data (+0x67E2000 to +0xABCE398,
//!   never its code), written once, before the title runs;
//! - `id:<name or hex id>`: each place the id is found in the title's store
//!   of values, plus the offset; written when found and again every 250 ms
//!   while the id is still there (the title may set its value again). Looked
//!   for every 10 s for the first five minutes, then every minute.
//!
//! The store of values (found by the probe, 11 Dec): an array of eight-byte
//! entries, a setting's id and then its value, every setting of the table in
//! its order, made while the title loads and kept at one address. The ids
//! are also in a list of ids alone and in a table of eight-byte ids, so a
//! place is taken only where it has the store's shape ([`in_store`]): small
//! numbers on both sides of the id, and another setting's id beside it. So
//! `id:graphicsAsyncCompute+4=1` sets the value of async compute.
//!
//! A look through the title's memory takes about two minutes (some 50 GB).
//! `@<address>` names where the probe found the id: that place is looked at
//! every 250 ms, and taken the moment the id is there in the store's shape,
//! so the value is set as soon as the store is made, if the title makes it
//! at the same address each run. The full looks go on beside it.
//!
//! Each write is logged with the value it replaced.
//!
//! `VIbe_SETTINGS_WATCH=<setting>[,<setting>]` (two at most): the CPU's own
//! watchpoints (debug registers, on every thread) on what the title does with
//! a setting, to find where it keeps the values it uses. For each setting two
//! are set: on its id in the descriptor table, from before the title runs (the
//! code that builds the store, and anything that looks the setting up by
//! it), and on its value in the store, once the store is found (whatever
//! unpacks the value, writes another over it, or writes over the store when
//! it is let go). Every read or write is logged once per place, as the
//! instruction's RVA in the image and the RVAs of the image's callers on the
//! stack, with a count.
//!
//! What the watch found (11 Dec): when the title loads its profile, it hands
//! each setting's value to its settings manager (+0x324AF60 and its siblings),
//! which writes it into the live table (+0x3248FB0: 32-byte entries, the id
//! first, the value at +0x10) only if the setting's bit is set in the
//! profile's flags (+0x3248DC0, words 200 to 235 of the profile's key and
//! value store). A setting never changed in a menu has no bit, so its loaded
//! value is passed over and the title keeps its own. `VIbe_SETTINGS_APPLY=1`
//! makes that last test pass (the bounds and the profile's readiness are
//! still checked): every value loaded is applied. With `VIbe_TITLE_POKE` on
//! the store, the values set there are the ones that reach the title.

use std::collections::BTreeSet;
#[cfg(windows)]
use std::collections::{BTreeMap, HashMap};
#[cfg(windows)]
use std::time::{Duration, Instant};

/// The build the offsets are for: its key ([`crate::build_key`]).
pub const BUILD: &str = "780e12cd9cd4766451cac342d9a53686d829c702f78d60c1a563fd79626e1da1";
/// The descriptor table, RVAs.
const DESCRIPTORS: (usize, usize) = (0x6C5_7400, 0x6C5_A400);
/// The slots some lookups hand out, RVAs.
#[cfg_attr(not(windows), allow(dead_code))]
const SLOTS: (usize, usize) = (0x98D_5600, 0x98D_5700);
/// The image's data and zero-filled data, RVAs: what `rva:` may write.
const DATA: (usize, usize) = (0x67E_2000, 0xABC_E398);
/// Where the title's store of values was made in every run looked at (11
/// Dec: 0x10B58_45EC to 0x132D0_EE5C): looked through alone, once a second,
/// for the first [`QUICK_FOR`], so a poke lands before the title applies the
/// store (about a minute and a half in). A look through all memory takes
/// about two minutes.
#[cfg_attr(not(windows), allow(dead_code))]
const STORE_BAND: (usize, usize) = (0x1_0000_0000, 0x1_4000_0000);
#[cfg_attr(not(windows), allow(dead_code))]
const QUICK_FOR: u64 = 240;
/// When the probe reports, from its start.
#[cfg_attr(not(windows), allow(dead_code))]
const REPORT_AT: [u64; 5] = [20, 60, 120, 240, 480];
/// A cluster: this many different ids...
const CLUSTER_IDS: usize = 3;
/// ...within this many bytes.
const CLUSTER_SPAN: usize = 4096;

/// The settings named so far: their names and ids (the hash of the name;
/// the four `quality_*` are quality descriptors whose names are not known).
pub const SETTINGS: &[(&str, u32)] = &[
    ("graphicsOutputAdapter", 0xAA20_AA70),
    ("graphicsOutputMonitor", 0x3184_717C),
    ("graphicsRefreshRate", 0x7C63_CAD6),
    ("graphicsResolution", 0x00ED_475F),
    ("graphicsSyncVsync", 0x2B24_9B1F),
    ("graphicsAsyncCompute", 0xD921_A108),
    ("graphicsDirectionalShadowQuality", 0x0678_45D0),
    ("graphicsLocalShadowQuality", 0x033B_5AE5),
    ("graphicsLightQuality", 0x7879_48BE),
    ("graphicsHairQuality", 0xEE70_C834),
    ("graphicsParticleQuality", 0x7E59_5E65),
    ("graphicsReflectionQuality", 0x0792_91C7),
    ("graphicsReflectionMirrorQuality", 0x3C4C_8C2B),
    ("graphicsSubsurfaceScatterQuality", 0xFFB7_91B5),
    ("graphicsTessellationQuality", 0x6FD2_7B8C),
    ("graphicsTextureQuality", 0x8D10_608A),
    ("graphicsVolumetricQuality", 0x355F_3065),
    ("graphicsWaterQuality", 0x58B0_108C),
    ("graphicsTerrainQuality", 0x75A4_AE89),
    ("graphicsVolumetricLighting", 0xF50F_1E3B),
    ("graphicsWaterLighting", 0xD8EE_22AE),
    ("rtDirectionalShadows", 0x1501_C237),
    ("rtLocalShadows", 0x24E6_FD43),
    ("rtLodLightShadows", 0x7EB7_28DD),
    ("rtDynamicShadows", 0x8EF0_E277),
    ("displayMotionBlur", 0xD99B_09FB),
    ("displayHdr", 0x8A3D_830D),
    ("quality_74561df8", 0x7456_1DF8),
    ("quality_1a0c2b79", 0x1A0C_2B79),
    ("quality_2d607f86", 0x2D60_7F86),
    ("quality_cbde4e12", 0xCBDE_4E12),
];

/// The hash the title names its settings by (Jenkins one-at-a-time over the
/// lowercased name).
pub fn name_hash(name: &str) -> u32 {
    let mut h: u32 = 0;
    for b in name.bytes() {
        h = h.wrapping_add(u32::from(b.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// A setting by its place in [`SETTINGS`]. What VIbe keeps of the ids it
/// looks for is kept this way, never as the ids themselves, so that its own
/// memory shows no copies of them to the scan.
pub type Setting = u8;

fn name_of(setting: Setting) -> &'static str {
    SETTINGS[usize::from(setting)].0
}

/// The setting with id `v`. A bitmap of the ids' low halves (in this
/// program's own zero-filled data, which the scan leaves out) turns away
/// almost every dword before the list is looked at.
pub fn setting_of(v: u32) -> Option<Setting> {
    static LOW: [u64; 1024] = {
        let mut bits = [0u64; 1024];
        let mut i = 0;
        while i < SETTINGS.len() {
            let l = (SETTINGS[i].1 & 0xFFFF) as usize;
            bits[l / 64] |= 1 << (l % 64);
            i += 1;
        }
        bits
    };
    let l = (v & 0xFFFF) as usize;
    if LOW[l / 64] & (1 << (l % 64)) == 0 {
        return None;
    }
    SETTINGS.iter().position(|&(_, id)| id == v).map(|i| i as Setting)
}

fn setting_named(what: &str) -> Option<Setting> {
    if let Some(hex) = what.strip_prefix("0x").or_else(|| what.strip_prefix("0X")) {
        return setting_of(u32::from_str_radix(hex, 16).ok()?);
    }
    SETTINGS.iter().position(|(n, _)| n.eq_ignore_ascii_case(what)).map(|i| i as Setting)
}

/// The settings gate's last step (RVA, build [`BUILD`]): after `add rsp,
/// 0x28`, a `jmp` to the test of the setting's bit in the profile's flags.
#[cfg_attr(not(windows), allow(dead_code))]
const GATE_TEST: usize = 0x324_8DF5;
#[cfg_attr(not(windows), allow(dead_code))]
const GATE_STOCK: [u8; 5] = [0xE9, 0x06, 0x82, 0x5A, 0xFF];
/// `mov al, 1; ret`: the bit taken as set.
#[cfg_attr(not(windows), allow(dead_code))]
const GATE_PATCHED: [u8; 5] = [0xB0, 0x01, 0xC3, 0x90, 0x90];

/// Whether every loaded value is to be applied (`VIbe_SETTINGS_APPLY=1`).
pub fn apply_asked() -> bool {
    std::env::var("VIbe_SETTINGS_APPLY").is_ok_and(|v| v.trim() == "1")
}

/// Whether the probe is asked for.
pub fn probe_asked() -> bool {
    std::env::var("VIbe_SETTINGS_PROBE").is_ok_and(|v| v.trim() == "1")
}

// ---------------------------------------------------------------- pokes

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    U8,
    U16,
    U32,
}

impl Width {
    fn bytes(self) -> usize {
        match self {
            Width::U8 => 1,
            Width::U16 => 2,
            Width::U32 => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A place in the image's data.
    Rva(usize),
    /// Each place a setting's id is found in a cluster.
    Id(Setting),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Poke {
    pub place: Place,
    /// Where the id was found before (`@`), looked at first.
    pub near: Option<usize>,
    pub offset: isize,
    pub value: u32,
    pub width: Width,
}

fn number(text: &str) -> Option<u64> {
    let text = text.trim();
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// One `VIbe_TITLE_POKE` entry; `Err` says what is wrong with it.
pub fn parse_poke(entry: &str) -> Result<Poke, String> {
    let entry = entry.trim();
    let (left, right) = entry.split_once('=').ok_or_else(|| format!("`{entry}`: no `=`"))?;
    let (value, width) = match right.rsplit_once(':') {
        Some((v, "u8")) => (v, Width::U8),
        Some((v, "u16")) => (v, Width::U16),
        Some((v, "u32")) => (v, Width::U32),
        Some((_, w)) => return Err(format!("`{entry}`: width `{w}` is not u8, u16 or u32")),
        None => (right, Width::U32),
    };
    let value = number(value).ok_or_else(|| format!("`{entry}`: `{value}` is not a number"))?;
    let (left, near) = match left.split_once('@') {
        Some((l, at)) => (l, Some(number(at).ok_or_else(|| format!("`{entry}`: `{at}` is not an address"))? as usize)),
        None => (left, None),
    };
    let max = match width {
        Width::U8 => 0xFF,
        Width::U16 => 0xFFFF,
        Width::U32 => 0xFFFF_FFFF,
    };
    if value > max {
        return Err(format!("`{entry}`: {value} does not fit {width:?}"));
    }
    let (place, offset) = match left.find(['+', '-']).filter(|&i| i > 0 && !left[..i].ends_with(':')) {
        Some(i) => {
            let magnitude = number(&left[i + 1..]).ok_or_else(|| format!("`{entry}`: bad offset"))?;
            let magnitude = isize::try_from(magnitude).map_err(|_| format!("`{entry}`: offset too large"))?;
            (&left[..i], if left.as_bytes()[i] == b'-' { -magnitude } else { magnitude })
        }
        None => (left, 0),
    };
    let place = if let Some(rva) = place.strip_prefix("rva:") {
        let hex = rva.trim().trim_start_matches("0x").trim_start_matches("0X");
        Place::Rva(usize::from_str_radix(hex, 16).map_err(|_| format!("`{entry}`: `{rva}` is not a hex RVA"))?)
    } else if let Some(id) = place.strip_prefix("id:") {
        Place::Id(setting_named(id.trim()).ok_or_else(|| format!("`{entry}`: `{id}` is not one of the settings named here"))?)
    } else {
        return Err(format!("`{entry}`: starts with neither `rva:` nor `id:`"));
    };
    if near.is_some() && matches!(place, Place::Rva(_)) {
        return Err(format!("`{entry}`: `@` is for `id:` places"));
    }
    if let Place::Rva(rva) = place {
        let at = rva.checked_add_signed(offset).ok_or_else(|| format!("`{entry}`: outside the image"))?;
        if at < DATA.0 || at + width.bytes() > DATA.1 {
            return Err(format!("`{entry}`: +{at:#x} is not in the image's data (+{:#x} to +{:#x})", DATA.0, DATA.1));
        }
    }
    Ok(Poke { place, near, offset, value: value as u32, width })
}

/// `VIbe_TITLE_POKE`, parsed; entries that do not parse are logged and left out.
pub fn asked_pokes() -> Vec<Poke> {
    let Ok(text) = std::env::var("VIbe_TITLE_POKE") else { return Vec::new() };
    text.split(',')
        .filter(|e| !e.trim().is_empty())
        .filter_map(|e| match parse_poke(e) {
            Ok(p) => Some(p),
            Err(why) => {
                tracing::warn!("title settings: VIbe_TITLE_POKE entry left out: {why}");
                None
            }
        })
        .collect()
}

// ---------------------------------------------------------------- finding

/// Where the settings' ids lie in `bytes` (a dword at a multiple of four,
/// `bytes` starting at `at`).
pub fn find_ids(bytes: &[u8], at: usize, out: &mut Vec<(usize, Setting)>) {
    let skip = (4 - at % 4) % 4;
    let Some(bytes) = bytes.get(skip..) else { return };
    for (i, word) in bytes.chunks_exact(4).enumerate() {
        if let Some(s) = setting_of(u32::from_le_bytes([word[0], word[1], word[2], word[3]])) {
            out.push((at + skip + i * 4, s));
        }
    }
}

/// Hits grouped: each run of hits no more than [`CLUSTER_SPAN`] apart, kept
/// when it has [`CLUSTER_IDS`] or more different ids.
pub fn clusters(hits: &[(usize, Setting)]) -> Vec<Vec<(usize, Setting)>> {
    let mut sorted = hits.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = Vec::new();
    let mut run: Vec<(usize, Setting)> = Vec::new();
    for hit in sorted {
        if run.last().is_some_and(|&(last, _)| hit.0 - last > CLUSTER_SPAN) {
            out.push(std::mem::take(&mut run));
        }
        run.push(hit);
    }
    out.push(run);
    out.retain(|run| run.iter().map(|&(_, id)| id).collect::<BTreeSet<_>>().len() >= CLUSTER_IDS);
    out
}

/// Whether an id lies in the store of values: `words` are the five dwords
/// from 8 bytes before the id to 8 bytes after it. The value after the id
/// and the one before it (the previous entry's) are small, and the entry
/// before or after is another setting's.
pub fn in_store(words: [u32; 5]) -> bool {
    let small = |v: u32| v < 0x100;
    setting_of(words[2]).is_some()
        && small(words[1])
        && small(words[3])
        && (setting_of(words[0]).is_some() || setting_of(words[4]).is_some())
}

/// Dwords that differ between `old` and `new` (same length, starting at
/// RVA `at`): (RVA, old, new).
pub fn changed_dwords(old: &[u8], new: &[u8], at: usize) -> Vec<(usize, u32, u32)> {
    old.chunks_exact(4)
        .zip(new.chunks_exact(4))
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| {
            (
                at + i * 4,
                u32::from_le_bytes([a[0], a[1], a[2], a[3]]),
                u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            )
        })
        .collect()
}

/// The setting whose id sits at or nearest before `rva` in the stock
/// descriptor table (`stock` starts at [`DESCRIPTORS`].0), within 0x40 bytes.
#[cfg_attr(not(windows), allow(dead_code))]
fn descriptor_near(stock: &[u8], rva: usize) -> Option<(&'static str, usize)> {
    let mut i = rva.checked_sub(DESCRIPTORS.0)? & !3;
    for _ in 0..=0x10 {
        let w = stock.get(i..i + 4)?;
        if let Some(s) = setting_of(u32::from_le_bytes([w[0], w[1], w[2], w[3]])) {
            return Some((name_of(s), rva - (DESCRIPTORS.0 + i)));
        }
        i = i.checked_sub(4)?;
    }
    None
}

#[cfg_attr(not(windows), allow(dead_code))]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().chunks(4).map(|c| c.concat()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- watching

/// Where each setting's id lies in the descriptor table (RVAs, build
/// [`BUILD`]), for `VIbe_SETTINGS_WATCH`.
pub const DESCRIPTOR_IDS: &[(&str, usize)] = &[
    ("graphicsWaterQuality", 0x6C5_9C30),
    ("graphicsAsyncCompute", 0x6C5_9C44),
    ("graphicsTextureQuality", 0x6C5_9BE0),
    ("graphicsDirectionalShadowQuality", 0x6C5_99C8),
    ("graphicsLocalShadowQuality", 0x6C5_9AC8),
    ("graphicsVolumetricQuality", 0x6C5_9C08),
    ("graphicsReflectionQuality", 0x6C5_9B40),
    ("graphicsParticleQuality", 0x6C5_9B18),
    ("graphicsTerrainQuality", 0x6C5_A028),
    ("graphicsTessellationQuality", 0x6C5_9BB8),
    ("graphicsLightQuality", 0x6C5_9AA0),
    ("graphicsHairQuality", 0x6C5_9A78),
    ("graphicsOutputAdapter", 0x6C5_A264),
    ("graphicsSyncVsync", 0x6C5_A304),
    ("graphicsWaterLighting", 0x6C5_A110),
    ("graphicsVolumetricLighting", 0x6C5_A0D0),
    ("graphicsReflectionMirrorQuality", 0x6C5_9AF0),
    ("graphicsSubsurfaceScatterQuality", 0x6C5_9B68),
];

/// The settings `text` names to watch (`VIbe_SETTINGS_WATCH`): two at most,
/// each one with a place in [`DESCRIPTOR_IDS`].
pub fn parse_watch(text: &str) -> Result<Vec<(Setting, usize)>, String> {
    let mut out = Vec::new();
    for name in text.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let setting = setting_named(name).ok_or_else(|| format!("`{name}` is not one of the settings named here"))?;
        let rva = DESCRIPTOR_IDS
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|&(_, rva)| rva)
            .ok_or_else(|| format!("`{name}`: its place in the descriptor table is not known"))?;
        if out.iter().any(|&(s, _)| s == setting) {
            continue;
        }
        out.push((setting, rva));
    }
    if out.len() > 2 {
        return Err(format!("{} settings named; two at most (the CPU has four watchpoints, two for each)", out.len()));
    }
    Ok(out)
}

/// `VIbe_SETTINGS_WATCH`, read; a bad value is logged and nothing is watched.
pub fn asked_watch() -> Vec<(Setting, usize)> {
    let Ok(text) = std::env::var("VIbe_SETTINGS_WATCH") else { return Vec::new() };
    parse_watch(&text).unwrap_or_else(|why| {
        tracing::warn!("title settings: VIbe_SETTINGS_WATCH left out: {why}");
        Vec::new()
    })
}

/// The bits of Dr7 that watch four bytes for reads and writes in each slot
/// of `on` (bit i: slot i), and the mask of the bits it owns.
pub fn dr7(on: u8) -> (u64, u64) {
    let mut bits = 0u64;
    let mut mask = 0u64;
    for i in 0..4 {
        mask |= (0b11u64 << (2 * i)) | (0b1111u64 << (16 + 4 * i));
        if on & (1 << i) != 0 {
            // Local enable; RW = 11 (reads and writes); LEN = 11 (four bytes).
            bits |= (1 << (2 * i)) | (0b11 << (16 + 4 * i)) | (0b11 << (18 + 4 * i));
        }
    }
    (bits, mask)
}

// ---------------------------------------------------------------- running

#[cfg(windows)]
mod memory {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOCACHE,
        PAGE_READWRITE, PAGE_WRITECOMBINE, VirtualQuery,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// The committed, readable and writable private regions: (start, size).
    pub fn regions() -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut at = 0usize;
        loop {
            let mut info = unsafe { std::mem::zeroed::<MEMORY_BASIC_INFORMATION>() };
            // SAFETY: a query of our own address space into a local.
            let got = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
            if got == 0 {
                break;
            }
            let start = info.BaseAddress as usize;
            let size = info.RegionSize;
            let p = info.Protect;
            let writable = p & (PAGE_READWRITE | PAGE_EXECUTE_READWRITE) != 0;
            let plain = p & (PAGE_GUARD | PAGE_NOCACHE | PAGE_WRITECOMBINE) == 0;
            if info.State == MEM_COMMIT && info.Type != MEM_IMAGE && writable && plain {
                out.push((start, size));
            }
            match start.checked_add(size) {
                Some(next) if next > at => at = next,
                _ => break,
            }
        }
        out
    }

    /// Up to `out.len()` bytes from `at`; how many were read (0 if the
    /// memory went away).
    pub fn read(at: usize, out: &mut [u8]) -> usize {
        let mut read = 0usize;
        // SAFETY: the system copies from our own process and reports a page
        // that cannot be read as a failure, not a fault.
        let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), out.len(), &mut read) };
        if ok == 0 { 0 } else { read }
    }

    pub fn lowest_priority() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
        // SAFETY: our own thread.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
    }
}

#[cfg(windows)]
mod hw {
    //! The CPU's watchpoints: four slots, set on every thread of the process
    //! but the one that sets them, and a handler that keeps each hit.
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

    use super::other_threads;

    use windows_sys::Win32::Foundation::{CloseHandle, EXCEPTION_SINGLE_STEP};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, CONTEXT, CONTEXT_DEBUG_REGISTERS_AMD64, EXCEPTION_CONTINUE_EXECUTION,
        EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, GetThreadContext, RtlCaptureStackBackTrace, SetThreadContext,
    };
    use windows_sys::Win32::System::Threading::{
        OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_SET_CONTEXT, THREAD_SUSPEND_RESUME,
    };

    /// Frames kept of each hit's stack.
    pub const FRAMES: usize = 20;
    /// Hits kept between two reports; past it they are counted only.
    const KEPT: usize = 1 << 16;
    /// Past this many hits the watch stops (a value read every frame).
    const MOST: u64 = 5_000_000;

    static ADDRESS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
    static ON: AtomicU8 = AtomicU8::new(0);
    static GENERATION: AtomicU32 = AtomicU32::new(1);
    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub struct Hit {
        pub slots: u8,
        pub rip: u64,
        pub frames: [u64; FRAMES],
    }

    static HITS: Mutex<Vec<Hit>> = Mutex::new(Vec::new());

    #[repr(C, align(16))]
    struct Aligned(CONTEXT);

    /// Slot `slot` watches four bytes at `at` (`None`: off).
    pub fn set(slot: usize, at: Option<usize>) {
        ADDRESS[slot].store(at.unwrap_or(0), Relaxed);
        match at {
            Some(_) => ON.fetch_or(1 << slot, Relaxed),
            None => ON.fetch_and(!(1 << slot), Relaxed),
        };
        GENERATION.fetch_add(1, Relaxed);
    }

    pub fn count() -> u64 {
        COUNT.load(Relaxed)
    }

    /// The handler, ahead of the others, and the room for hits.
    pub fn install() {
        HITS.lock().unwrap_or_else(|e| e.into_inner()).reserve_exact(KEPT);
        // SAFETY: a handler that touches only the context it is given and
        // memory reserved above.
        unsafe { AddVectoredExceptionHandler(1, Some(on_step)) };
    }

    /// The hits kept since the last call.
    pub fn take() -> Vec<Hit> {
        let mut hits = HITS.lock().unwrap_or_else(|e| e.into_inner());
        hits.drain(..).collect()
    }

    fn sync(c: &mut CONTEXT) {
        let (bits, mask) = super::dr7(ON.load(Relaxed));
        c.Dr0 = ADDRESS[0].load(Relaxed) as u64;
        c.Dr1 = ADDRESS[1].load(Relaxed) as u64;
        c.Dr2 = ADDRESS[2].load(Relaxed) as u64;
        c.Dr3 = ADDRESS[3].load(Relaxed) as u64;
        c.Dr7 = (c.Dr7 & !mask) | bits;
    }

    unsafe extern "system" fn on_step(info: *mut EXCEPTION_POINTERS) -> i32 {
        // SAFETY: the system passes the exception being dispatched.
        let (record, context) = unsafe { (&*(*info).ExceptionRecord, &mut *(*info).ContextRecord) };
        if record.ExceptionCode != EXCEPTION_SINGLE_STEP || context.Dr6 & 0xF == 0 {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        // A watchpoint: ours (nothing else here sets them). Its slots, and the
        // thread's registers brought up to date (a slot let go stops here).
        let slots = (context.Dr6 & 0xF) as u8;
        context.Dr6 = 0;
        if COUNT.fetch_add(1, Relaxed) >= MOST {
            ON.store(0, Relaxed);
            GENERATION.fetch_add(1, Relaxed);
        }
        sync(context);
        let mut frames = [std::ptr::null_mut(); FRAMES];
        // SAFETY: fills the array given, of that length.
        let n = unsafe { RtlCaptureStackBackTrace(0, FRAMES as u32, frames.as_mut_ptr(), std::ptr::null_mut()) } as usize;
        if let Ok(mut hits) = HITS.try_lock()
            && hits.len() < hits.capacity()
        {
            let mut kept = [0u64; FRAMES];
            for (k, f) in kept.iter_mut().zip(&frames[..n]) {
                *k = *f as u64;
            }
            hits.push(Hit { slots, rip: context.Rip, frames: kept });
        }
        EXCEPTION_CONTINUE_EXECUTION
    }

    /// Brings every other thread's watchpoints up to date: those set for an
    /// older generation, and threads not seen before.
    pub fn apply(done: &mut HashMap<u32, u32>) {
        let generation = GENERATION.load(Relaxed);
        let threads = other_threads();
        done.retain(|id, _| threads.contains(id));
        for id in threads {
            if done.get(&id) == Some(&generation) {
                continue;
            }
            // SAFETY: opens a thread of our own process.
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_SET_CONTEXT, 0, id) };
            if thread.is_null() {
                continue;
            }
            // SAFETY: a thread of this process, not this one; suspended only
            // while its debug registers are read and set (nothing allocated).
            unsafe {
                if SuspendThread(thread) != u32::MAX {
                    let mut context = Aligned(std::mem::zeroed());
                    context.0.ContextFlags = CONTEXT_DEBUG_REGISTERS_AMD64;
                    if GetThreadContext(thread, &mut context.0) != 0 {
                        sync(&mut context.0);
                        context.0.ContextFlags = CONTEXT_DEBUG_REGISTERS_AMD64;
                        if SetThreadContext(thread, &context.0) != 0 {
                            done.insert(id, generation);
                        }
                    }
                    ResumeThread(thread);
                }
                CloseHandle(thread);
            }
        }
    }
}

#[cfg(windows)]
/// The settings' ids in the process's memory, but for `skip` (our own
/// copies: (start, length)) and the title's image (its descriptors are
/// reported apart); and how many bytes were looked through.
fn scan(image: (usize, usize), skip: &[(usize, usize)], window: Option<(usize, usize)>) -> (Vec<(usize, Setting)>, usize) {
    const CHUNK: usize = 4 << 20;
    let mut buf = vec![0u8; CHUNK];
    let mut hits = Vec::new();
    let mut scanned = 0usize;
    let ours = (buf.as_ptr() as usize, buf.len());
    let overlaps = |a: usize, n: usize, (b, m): (usize, usize)| a < b + m && b < a + n;
    for (start, size) in memory::regions() {
        if overlaps(start, size, image) {
            continue;
        }
        let (mut at, mut end) = (start, start + size);
        if let Some((lo, hi)) = window {
            at = at.max(lo);
            end = end.min(hi);
            if at >= end {
                continue;
            }
        }
        while at < end {
            let len = CHUNK.min(end - at);
            if overlaps(at, len, ours) || skip.iter().any(|&s| overlaps(at, len, s)) {
                at += len;
                continue;
            }
            let got = memory::read(at, &mut buf[..len]);
            if got == 0 {
                break;
            }
            find_ids(&buf[..got], at, &mut hits);
            scanned += got;
            at += got;
        }
    }
    (hits, scanned)
}

#[cfg(windows)]
fn around(at: usize, before: usize, after: usize) -> String {
    let mut buf = vec![0u8; before + after];
    let got = memory::read(at - before, &mut buf);
    if got < buf.len() { "(gone)".into() } else { format!("{} | {}", hex(&buf[..before]), hex(&buf[before..])) }
}

#[cfg(windows)]
unsafe fn write(at: usize, poke: &Poke) -> u32 {
    // SAFETY (caller): `at` is the title's writable memory, `poke.width`
    // bytes, which stays mapped.
    unsafe {
        match poke.width {
            Width::U8 => {
                let p = at as *mut u8;
                let old = p.read_volatile();
                p.write_volatile(poke.value as u8);
                u32::from(old)
            }
            Width::U16 => {
                let p = at as *mut u16;
                let old = p.read_unaligned();
                p.write_unaligned(poke.value as u16);
                u32::from(old)
            }
            Width::U32 => {
                let p = at as *mut u32;
                let old = p.read_unaligned();
                p.write_unaligned(poke.value);
                old
            }
        }
    }
}

/// Writes `new` over `stock` at `at`, in code, if the bytes there are
/// `stock`.
///
/// # Safety
///
/// `at` is mapped code of the title's image that no thread runs yet.
#[cfg(windows)]
unsafe fn patch_code(at: usize, stock: &[u8], new: &[u8]) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY (caller): mapped code.
    let now = unsafe { std::slice::from_raw_parts(at as *const u8, stock.len()) };
    if now != stock {
        return Err(format!("the bytes at the gate are not the stock ones ({now:02x?})"));
    }
    let mut old = 0u32;
    // SAFETY: our own process's mapped image; the protection is put back.
    unsafe {
        if VirtualProtect(at as *const _, new.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("the code could not be made writable".into());
        }
        std::ptr::copy_nonoverlapping(new.as_ptr(), at as *mut u8, new.len());
        VirtualProtect(at as *const _, new.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, new.len());
    }
    Ok(())
}

/// Starts the probe and the pokes asked for, for the title mapped at `base`
/// (`size` bytes) from the executable whose BLAKE3 is `hash` (hex): the
/// `rva:` pokes are written now, the rest on a thread. `Ok(None)`: nothing
/// asked for; `Ok(Some(n))`: started, with `n` pokes. `Err`: not the build
/// the offsets are for, nothing done.
///
/// # Safety
///
/// `base` is the start of the mapped image of that executable, which stays
/// mapped while the title runs, and none of its code has run yet.
#[cfg(windows)]
pub unsafe fn start(base: usize, size: usize, hash: &str) -> Result<Option<usize>, String> {
    let probe = probe_asked();
    let pokes = asked_pokes();
    let watch = asked_watch();
    let apply = apply_asked();
    if !probe && pokes.is_empty() && watch.is_empty() && !apply {
        return Ok(None);
    }
    let count = pokes.len();
    if crate::build_key(hash) != BUILD {
        return Err("no offsets of the title's settings for this build".into());
    }
    if DATA.1 > size || SLOTS.1 > size || DESCRIPTORS.1 > size {
        return Err("the image is smaller than the settings' offsets".into());
    }
    if apply {
        // SAFETY: the image's code, mapped and checked against its stock
        // bytes; nothing of the title runs yet.
        match unsafe { patch_code(base + GATE_TEST, &GATE_STOCK, &GATE_PATCHED) } {
            Ok(()) => tracing::info!(
                "title settings: every loaded setting value is applied (VIbe_SETTINGS_APPLY=1: the profile's flag of each taken as set)"
            ),
            Err(why) => tracing::warn!("title settings: VIbe_SETTINGS_APPLY left out: {why}"),
        }
    }
    for poke in pokes.iter().filter(|p| matches!(p.place, Place::Rva(_))) {
        let Place::Rva(rva) = poke.place else { continue };
        let at = rva.wrapping_add_signed(poke.offset);
        // SAFETY: checked to lie in the image's data when parsed; nothing of
        // the title runs yet.
        let old = unsafe { write(base + at, poke) };
        tracing::info!(
            "title settings: +{at:#x} set to {:#x} ({:?}), was {old:#x} (VIbe_TITLE_POKE)",
            poke.value,
            poke.width
        );
    }
    // SAFETY: the image's data, mapped; read before the title runs, so stock.
    let stock = unsafe { std::slice::from_raw_parts((base + DESCRIPTORS.0) as *const u8, DESCRIPTORS.1 - DESCRIPTORS.0) }.to_vec();
    let id_pokes: Vec<Poke> = pokes.into_iter().filter(|p| matches!(p.place, Place::Id(_))).collect();
    if !watch.is_empty() {
        hw::install();
        for (k, &(setting, rva)) in watch.iter().enumerate() {
            hw::set(2 * k, Some(base + rva));
            tracing::info!(
                "title settings: watching {} (VIbe_SETTINGS_WATCH): its id in the descriptor table (+{rva:#x}) from the start, its value in the store once found",
                name_of(setting)
            );
        }
    }
    std::thread::Builder::new()
        .name("title settings".into())
        .spawn(move || run(base, size, stock, probe, id_pokes, watch))
        .map(|_| Some(count))
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn run(base: usize, size: usize, stock: Vec<u8>, probe: bool, pokes: Vec<Poke>, watch: Vec<(Setting, usize)>) {
    memory::lowest_priority();
    let began = Instant::now();
    let slots = |base: usize| -> Vec<u8> {
        // SAFETY: the image's zero-filled data, mapped while the title runs.
        unsafe { std::slice::from_raw_parts((base + SLOTS.0) as *const u8, SLOTS.1 - SLOTS.0) }.to_vec()
    };
    let mut last_slots = slots(base);
    let mut reports = REPORT_AT.iter().copied().peekable();
    let mut next_look = Duration::from_secs(5);
    let mut next_quick = Duration::from_secs(1);
    // Where the poked ids were found: (address of the id, poke).
    let mut targets: HashMap<usize, Poke> = HashMap::new();
    let mut reported_targets: BTreeSet<usize> = BTreeSet::new();
    // The watch: threads brought up to date, the store's place of each
    // watched value, and what was hit, by place.
    let mut watched_threads = HashMap::new();
    let mut watched_store: Vec<Option<usize>> = vec![None; watch.len()];
    let mut seen: HashMap<(u8, u64, Vec<u64>), u64> = HashMap::new();
    let mut last_watch_report = Instant::now();
    loop {
        let now = began.elapsed();
        if !watch.is_empty() {
            hw::apply(&mut watched_threads);
            watch_report(base, size, &watch, &mut seen, &mut last_watch_report);
        }
        let report = probe && reports.peek().is_some_and(|&s| now >= Duration::from_secs(s));
        let wanted = !pokes.is_empty() || watched_store.iter().any(Option::is_none);
        // The first minutes: the band the store is made in, once a second;
        // then all memory, every so often.
        let early = now < Duration::from_secs(QUICK_FOR);
        let quick = wanted && early && now >= next_quick;
        let look = wanted && !early && now >= next_look;
        if report || look || quick {
            let window = if report || look { None } else { Some(STORE_BAND) };
            let (hits, scanned) = scan((base, size), &[(stock.as_ptr() as usize, stock.len())], window);
            let found = clusters(&hits);
            if quick {
                next_quick = now + Duration::from_secs(1);
            }
            if look || quick {
                if look {
                    next_look = now + if now < Duration::from_secs(300) { Duration::from_secs(10) } else { Duration::from_secs(60) };
                }
                for run in &found {
                    for &(at, id) in run {
                        let mut near = [0u8; 20];
                        let shaped = at >= 8
                            && memory::read(at - 8, &mut near) == 20
                            && in_store(std::array::from_fn(|i| {
                                u32::from_le_bytes([near[i * 4], near[i * 4 + 1], near[i * 4 + 2], near[i * 4 + 3]])
                            }));
                        if !shaped {
                            continue;
                        }
                        for poke in pokes.iter().filter(|p| p.place == Place::Id(id)) {
                            targets.insert(at, *poke);
                        }
                        for (k, &(setting, _)) in watch.iter().enumerate() {
                            if setting == id && watched_store[k] != Some(at) {
                                watched_store[k] = Some(at);
                                hw::set(2 * k + 1, Some(at + 4));
                                tracing::info!(
                                    "title settings: watching {}'s value in the store at {:#x}, {:.1} s in",
                                    name_of(setting),
                                    at + 4,
                                    began.elapsed().as_secs_f32()
                                );
                            }
                        }
                    }
                }
            }
            if report {
                let s = reports.next().unwrap_or_default();
                report_now(base, s, &stock, &mut last_slots, &hits, &found, scanned);
            }
        }
        // Places named with `@`: taken the moment the store is there.
        for poke in &pokes {
            let Some(at) = poke.near else { continue };
            if targets.contains_key(&at) || at < 8 {
                continue;
            }
            let mut near = [0u8; 20];
            if memory::read(at - 8, &mut near) != 20 {
                continue;
            }
            let words: [u32; 5] =
                std::array::from_fn(|i| u32::from_le_bytes([near[i * 4], near[i * 4 + 1], near[i * 4 + 2], near[i * 4 + 3]]));
            if setting_of(words[2]).map(Place::Id) == Some(poke.place) && in_store(words) {
                tracing::info!("title settings: the store is at {at:#x} as named (VIbe_TITLE_POKE @), {:.1} s in", began.elapsed().as_secs_f32());
                targets.insert(at, *poke);
            }
        }
        // A watched store's id gone: its slot let go (looked for again).
        for (k, place) in watched_store.iter_mut().enumerate() {
            let Some(at) = *place else { continue };
            let mut id = [0u8; 4];
            if memory::read(at, &mut id) != 4 || setting_of(u32::from_le_bytes(id)) != Some(watch[k].0) {
                tracing::info!(
                    "title settings: {}'s id at {at:#x} is gone, {:.1} s in; its value is no longer watched there",
                    name_of(watch[k].0),
                    began.elapsed().as_secs_f32()
                );
                hw::set(2 * k + 1, None);
                *place = None;
            }
        }
        // The pokes: again while their id is still where it was.
        targets.retain(|&at, poke| {
            let mut id = [0u8; 4];
            if memory::read(at, &mut id) != 4 || setting_of(u32::from_le_bytes(id)).map(Place::Id) != Some(poke.place) {
                tracing::info!("title settings: the id at {at:#x} is gone; no longer set there");
                return false;
            }
            let to = at.wrapping_add_signed(poke.offset);
            let mut was = [0u8; 4];
            let n = poke.width.bytes();
            if memory::read(to, &mut was[..n]) != n {
                return false;
            }
            let was = u32::from_le_bytes(was);
            if was != poke.value {
                // SAFETY: memory just read, in a committed writable region the
                // id was found in, the poke's width.
                let old = unsafe { write(to, poke) };
                if reported_targets.insert(to) {
                    let Place::Id(id) = poke.place else { return true };
                    tracing::info!(
                        "title settings: {} at {at:#x}: {to:#x} set to {:#x} ({:?}), was {old:#x} (VIbe_TITLE_POKE)",
                        name_of(id),
                        poke.value,
                        poke.width
                    );
                }
            }
            true
        });
        if pokes.is_empty() && watch.is_empty() && (!probe || reports.peek().is_none()) {
            // (`VIbe_SETTINGS_APPLY` alone needs no thread: its patch is made.)
            tracing::info!("title settings: the probe is done");
            return;
        }
        // New threads get the watchpoints soon after they start.
        let tick = if !watch.is_empty() && began.elapsed() < Duration::from_secs(120) { 20 } else { 250 };
        std::thread::sleep(Duration::from_millis(tick));
    }
}

/// What the watchpoints caught since the last call: each place (slot, the
/// instruction, the image's callers) logged the first time, and a count of
/// the busiest places every 30 s.
#[cfg(windows)]
fn watch_report(
    base: usize,
    size: usize,
    watch: &[(Setting, usize)],
    seen: &mut HashMap<(u8, u64, Vec<u64>), u64>,
    last: &mut Instant,
) {
    let rva = |a: u64| -> Option<u64> { (a as usize).checked_sub(base).filter(|&r| r < size).map(|r| r as u64) };
    let what = |slots: u8| -> String {
        (0..4)
            .filter(|i| slots & (1 << i) != 0)
            .filter_map(|i| {
                let (setting, _) = watch.get(i / 2)?;
                Some(format!("{} {}", name_of(*setting), if i % 2 == 0 { "id in the table" } else { "value in the store" }))
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    for hit in hw::take() {
        let callers: Vec<u64> = hit.frames.iter().filter_map(|&f| rva(f)).take(8).collect();
        let key = (hit.slots, hit.rip, callers);
        let first = !seen.contains_key(&key);
        *seen.entry(key.clone()).or_insert(0) += 1;
        if first && seen.len() <= 400 {
            let at = rva(hit.rip).map_or(format!("{:#x} (not the title's image)", hit.rip), |r| format!("+{r:#x}"));
            let callers = key.2.iter().map(|r| format!("+{r:#x}")).collect::<Vec<_>>().join(" < ");
            tracing::info!("title settings watch: {} touched at {at}, called from {callers}", what(hit.slots));
        }
    }
    if last.elapsed() >= Duration::from_secs(30) && !seen.is_empty() {
        *last = Instant::now();
        let mut places: Vec<_> = seen.iter().collect();
        places.sort_by(|a, b| b.1.cmp(a.1));
        tracing::info!("title settings watch: {} hits in all, {} places; the most:", hw::count(), places.len());
        for ((slots, rip, _), n) in places.iter().take(12) {
            let at = rva(*rip).map_or(format!("{rip:#x}"), |r| format!("+{r:#x}"));
            tracing::info!("title settings watch:   {n:>8} {} at {at}", what(*slots));
        }
    }
}

#[cfg(windows)]
fn report_now(
    base: usize,
    seconds: u64,
    stock: &[u8],
    last_slots: &mut Vec<u8>,
    hits: &[(usize, Setting)],
    found: &[Vec<(usize, Setting)>],
    scanned: usize,
) {
    // SAFETY: the image's data, mapped while the title runs.
    let table = unsafe { std::slice::from_raw_parts((base + DESCRIPTORS.0) as *const u8, DESCRIPTORS.1 - DESCRIPTORS.0) };
    let changed = changed_dwords(stock, table, DESCRIPTORS.0);
    tracing::info!("title settings probe at {seconds} s: {} dword(s) of the descriptor table changed since the start", changed.len());
    for &(rva, old, new) in changed.iter().take(200) {
        let near = descriptor_near(stock, rva).map_or(String::new(), |(n, d)| format!(" ({n} +{d:#x})"));
        tracing::info!("title settings:   +{rva:#x} {old:#010x} -> {new:#010x}{near}");
    }
    // SAFETY: as above.
    let slots = unsafe { std::slice::from_raw_parts((base + SLOTS.0) as *const u8, SLOTS.1 - SLOTS.0) }.to_vec();
    let set: Vec<String> = slots
        .chunks_exact(4)
        .enumerate()
        .filter(|(_, w)| w.iter().any(|&b| b != 0))
        .map(|(i, w)| format!("+{:#x}={}", SLOTS.0 + i * 4, hex(w)))
        .collect();
    tracing::info!("title settings:   slots not zero: {}", if set.is_empty() { "none".into() } else { set.join(", ") });
    for (rva, old, new) in changed_dwords(last_slots, &slots, SLOTS.0) {
        tracing::info!("title settings:   slot +{rva:#x} {old:#010x} -> {new:#010x}");
    }
    *last_slots = slots;
    let mut per_id: BTreeMap<Setting, usize> = BTreeMap::new();
    for &(_, id) in hits {
        *per_id.entry(id).or_default() += 1;
    }
    tracing::info!(
        "title settings:   {} MB of the title's memory looked through: {} hit(s) of {} id(s), {} cluster(s)",
        scanned >> 20,
        hits.len(),
        per_id.len(),
        found.len()
    );
    for (n, run) in found.iter().take(20).enumerate() {
        let distinct = run.iter().map(|&(_, i)| i).collect::<BTreeSet<_>>().len();
        tracing::info!(
            "title settings:   cluster {n}: {} hit(s) of {distinct} id(s) from {:#x} to {:#x}",
            run.len(),
            run[0].0,
            run[run.len() - 1].0
        );
        for &(at, id) in run.iter().take(64) {
            tracing::info!("title settings:     {at:#x} {:<34} {}", name_of(id), around(at, 16, 32));
        }
    }
    let lone: Vec<String> = per_id
        .iter()
        .filter(|(id, _)| !found.iter().flatten().any(|(_, i)| i == *id))
        .map(|(id, n)| format!("{} x{n}", name_of(*id)))
        .collect();
    if !lone.is_empty() {
        tracing::info!("title settings:   ids found only outside clusters: {}", lone.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_setting_is_the_hash_of_its_name() {
        for &(name, id) in SETTINGS.iter().filter(|(n, _)| !n.starts_with("quality_")) {
            assert_eq!(name_hash(name), id, "{name}");
        }
        // As the title spells them.
        assert_eq!(name_hash("GRAPHICSASYNCCOMPUTE"), name_hash("graphicsAsyncCompute"));
    }

    #[test]
    fn pokes_parse() {
        assert_eq!(
            parse_poke("id:graphicsAsyncCompute+4=0").unwrap(),
            Poke { place: Place::Id(setting_named("graphicsAsyncCompute").unwrap()), near: None, offset: 4, value: 0, width: Width::U32 }
        );
        assert_eq!(
            parse_poke(" id:0xd921a108-0x8=1:u8 ").unwrap(),
            Poke { place: Place::Id(setting_named("graphicsAsyncCompute").unwrap()), near: None, offset: -8, value: 1, width: Width::U8 }
        );
        assert_eq!(
            parse_poke("rva:6c59c48=0").unwrap(),
            Poke { place: Place::Rva(0x6C5_9C48), near: None, offset: 0, value: 0, width: Width::U32 }
        );
        assert_eq!(parse_poke("rva:0x98d56cc+1=2:u8").unwrap().offset, 1);
        let p = parse_poke("id:graphicsAsyncCompute+4@0x132d0f8f4=1").unwrap();
        assert_eq!((p.near, p.offset, p.value), (Some(0x1_32D0_F8F4), 4, 1));
        assert!(parse_poke("rva:6c59c48@0x1000=0").is_err(), "@ is for ids");
        assert!(parse_poke("id:graphicsAsyncCompute@nowhere=1").is_err());
    }

    #[test]
    fn bad_pokes_are_refused() {
        assert!(parse_poke("rva:1000=0").is_err(), "the image's code");
        assert!(parse_poke("rva:6c59c48=256:u8").is_err());
        assert!(parse_poke("id:noSuchSetting=1").is_err());
        assert!(parse_poke("id:0x12345678=1").is_err(), "an id not named here");
        assert!(parse_poke("id:graphicsAsyncCompute+4").is_err());
        assert!(parse_poke("graphicsAsyncCompute=1").is_err());
        assert!(parse_poke("rva:6c59c48=1:u64").is_err());
    }

    #[test]
    fn ids_are_found_on_dword_bounds() {
        let async_compute = setting_named("graphicsAsyncCompute").unwrap();
        let mut bytes = vec![0u8; 32];
        bytes[8..12].copy_from_slice(&0xD921_A108u32.to_le_bytes());
        bytes[17..21].copy_from_slice(&0xD921_A108u32.to_le_bytes()); // off the bound
        let mut out = Vec::new();
        find_ids(&bytes, 0x1000, &mut out);
        assert_eq!(out, vec![(0x1008, async_compute)]);
        // A buffer that starts off a bound is read from the next one.
        out.clear();
        find_ids(&bytes[2..], 0x1002, &mut out);
        assert_eq!(out, vec![(0x1008, async_compute)]);
    }

    #[test]
    fn clusters_need_three_different_ids_close_together() {
        let hits = [
            (0x1000, 1),
            (0x1010, 2),
            (0x1020, 2),
            (0x10_0000, 1),
            (0x10_0008, 2),
            (0x10_0010, 3),
            (0x10_0f00, 4),
            (0x90_0000, 5),
        ];
        let found = clusters(&hits);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].len(), 4);
        assert_eq!(found[0][0].0, 0x10_0000);
        assert!(clusters(&[]).is_empty());
    }

    #[test]
    fn every_id_is_found_and_no_other() {
        for (i, &(_, id)) in SETTINGS.iter().enumerate() {
            assert_eq!(setting_of(id), Some(i as Setting));
            assert_eq!(setting_of(id ^ 0x8000_0000), None);
        }
        assert_eq!(setting_of(0), None);
        assert!(SETTINGS.len() <= usize::from(Setting::MAX));
    }

    /// The three shapes the probe saw around async compute's id (11 Dec): only
    /// the store of values is taken.
    #[test]
    fn only_the_store_of_values_is_poked() {
        let water = 0x58B0_108C;
        let async_compute = 0xD921_A108;
        // The store: water 3, async compute 0, an id not named here, 3.
        assert!(in_store([water, 3, async_compute, 0, 0xBB6B_B541]));
        // The list of ids alone.
        assert!(!in_store([0x355F_3065, water, async_compute, 0xBB6B_B541, 0x13E1_389A]));
        // The table of eight-byte ids: the entry before is (water, 4).
        assert!(!in_store([4, 0, async_compute, 0, 0]));
        assert!(!in_store([0, 0, async_compute, 0, 4]));
        // Not an id at all.
        assert!(!in_store([water, 3, 0x1234_5678, 0, water]));
    }

    #[test]
    fn watched_settings_are_named_and_placed() {
        for &(name, rva) in DESCRIPTOR_IDS {
            assert!(setting_named(name).is_some(), "{name}");
            assert!((DESCRIPTORS.0..DESCRIPTORS.1).contains(&rva), "{name}");
            assert_eq!(rva % 4, 0, "{name}");
        }
        let w = parse_watch("graphicsWaterQuality, graphicsAsyncCompute").unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].1, 0x6C5_9C30);
        assert!(parse_watch("graphicsWaterQuality,graphicsAsyncCompute,graphicsHairQuality").is_err());
        assert!(parse_watch("rtDirectionalShadows").is_err(), "no known place in the table");
        assert!(parse_watch("noSuchSetting").is_err());
        assert_eq!(parse_watch("graphicsWaterQuality,graphicsWaterQuality").unwrap().len(), 1);
    }

    #[test]
    fn dr7_watches_four_bytes_for_reads_and_writes() {
        let (bits, mask) = dr7(0b0101);
        assert_eq!(bits & 0xFF, 0b0001_0001, "slots 0 and 2 locally on");
        assert_eq!(bits >> 16 & 0xF, 0xF, "slot 0: reads and writes, four bytes");
        assert_eq!(bits >> 20 & 0xF, 0, "slot 1 off");
        assert_eq!(bits >> 24 & 0xF, 0xF, "slot 2 on");
        assert_eq!(mask, 0xFFFF_00FF);
        assert_eq!(dr7(0).0, 0);
    }

    #[test]
    fn the_gate_patch_is_the_same_length_and_returns_true() {
        assert_eq!(GATE_STOCK.len(), GATE_PATCHED.len());
        assert_eq!(GATE_STOCK[0], 0xE9, "a jmp rel32");
        // jmp from the gate to the flag test at +0x27F1000.
        let rel = i32::from_le_bytes([GATE_STOCK[1], GATE_STOCK[2], GATE_STOCK[3], GATE_STOCK[4]]);
        assert_eq!((GATE_TEST as i64 + 5 + i64::from(rel)) as usize, 0x27F_1000);
        assert_eq!(&GATE_PATCHED[..3], &[0xB0, 0x01, 0xC3], "mov al, 1; ret");
    }

    #[test]
    fn changes_are_listed_by_dword() {
        let old = [0u8; 12];
        let mut new = old;
        new[5] = 7;
        assert_eq!(changed_dwords(&old, &new, 0x100), vec![(0x104, 0, 0x700)]);
    }

    #[test]
    fn a_change_is_named_by_the_descriptor_before_it() {
        let mut stock = vec![0u8; 0x100];
        stock[0x40..0x44].copy_from_slice(&0xD921_A108u32.to_le_bytes());
        assert_eq!(descriptor_near(&stock, DESCRIPTORS.0 + 0x48), Some(("graphicsAsyncCompute", 8)));
        assert_eq!(descriptor_near(&stock, DESCRIPTORS.0 + 0x10), None);
    }
}

/// The ids of this process's threads but the caller's.
#[cfg(windows)]
fn other_threads() -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
    // SAFETY: plain queries and a snapshot of this process's threads.
    let (me, process, snapshot) =
        unsafe { (GetCurrentThreadId(), GetCurrentProcessId(), CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut ids = Vec::new();
    // SAFETY: zeroed is a valid THREADENTRY32; its size is set before use.
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<THREADENTRY32>() as u32;
    // SAFETY: `snapshot` is open; `entry` is sized.
    let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == process && entry.th32ThreadID != me {
            ids.push(entry.th32ThreadID);
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
    }
    // SAFETY: we opened it.
    unsafe { CloseHandle(snapshot) };
    ids
}
