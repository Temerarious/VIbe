//! The title's quality levels kept from one start to the next
//! (`VIbe_TITLE_LEVELS=1`, off without it; Experimental!).
//!
//! The title keeps its settings in one object, the one every reader asks
//! for through a getter. It fills that object from its settings file at
//! load, and that file holds the on/off and number settings but none of the
//! quality levels (sun shadows, local shadows, volumetrics, water,
//! textures...): the console build has no names for their values, so it
//! writes none of them. A level chosen in the settings menu is in use until
//! the title stops, and the next start is back at the title's own. (Run of
//! 11 December 21:49 and 21:54: with every loaded value applied, the
//! graphics block was made at its default size, 2,085 MB, against 1,936 MB
//! at the lowest levels.)
//!
//! So VIbe keeps them itself, in `%LOCALAPPDATA%\VIbe\title-levels.txt`
//! (`name=value` a line):
//!
//! - Until the settings menu is first built in a run (`title_menu::OPENED`),
//!   the levels of the file are put into the object the getter hands out,
//!   and into the object the apply function is given, before either is
//!   read: so the targets that depend on them (the sun's shadow cascades,
//!   the local lights' shadow atlases, the graphics block) are made at the
//!   kept levels from the start, once.
//! - From then on the player may change them: after each apply the levels
//!   in the object are read, and written to the file when they differ.
//!
//! The menu shows something else: the settings manager's own table, which
//! the title fills from the player's profile. The levels are not in the
//! profile either, so the menu showed the title's defaults and most of its
//! rows (contact and grass shadows, detail distances, the preset...) were
//! lost at every start: the 29 levels below are only part of what the menu
//! sets. (Runs of 11 December 22:09 and 22:15: the block 2,022 MB after the
//! player's choices, 2,039 MB with the 29 put back.) So the manager's own
//! setter (+0x324B030: the manager, the group's id, the setting's id, a
//! pointer to the value; every change from the profile or the menu goes
//! through it, to the one writer of the table, +0x3248FB0) is hooked too:
//!
//! - from the menu's first build on, every value it is given is kept, in
//!   `%LOCALAPPDATA%\VIbe\title-settings.txt` (`group.setting=value`, hex
//!   ids);
//! - at the first call of a run (the profile being loaded), every kept value
//!   the profile does not hand over is given to it by the title's own
//!   setter, and a kept value it does hand over replaces the profile's: so
//!   the menu shows what was chosen, and the title applies it as its own.
//!
//! Build [`BUILD`], image offsets. The getter, the apply function and the
//! levels' offsets are from a VTLE build's notes (credit to The VTLE Project Umbrella
//! teams); the code is our own. Every site's bytes are compared before
//! anything is written: another build is left alone and said so.

use std::path::PathBuf;

/// The build the offsets are for: its key ([`crate::build_key`]).
pub const BUILD: &str = crate::title_settings::BUILD;

/// The getter's thunk: `jmp +0x504C1C0`.
const THUNK: usize = 0x504_C1B0;
const THUNK_BYTES: [u8; 5] = [0xE9, 0x0B, 0x00, 0x00, 0x00];
/// The getter: `sub rsp,28h; mov rax,[..]; lea rdx,[..]; mov rcx,[rax+8];
/// mov rax,[rcx]; mov rax,[rax+48h]`.
const GETTER: usize = 0x504_C1C0;
const GETTER_HEAD: [u8; 29] = [
    0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x15, 0x7B, 0xA8, 0x05, 0x48, 0x8D, 0x15, 0x3E, 0x78, 0x02, 0x00, 0x48, 0x8B,
    0x48, 0x08, 0x48, 0x8B, 0x01, 0x48, 0x8B, 0x40, 0x48,
];
/// The apply function: `push rsi; push rdi; push rbp; push rbx; sub rsp,38h;
/// vmovaps [rsp+20h],xmm6; mov ebx,edx; mov rsi,rcx; test dl,dl`.
const APPLY: usize = 0x224_34A0;
const APPLY_HEAD: [u8; 21] = [
    0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x38, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x20, 0x89, 0xD3, 0x48, 0x89, 0xCE, 0x84,
    0xD2,
];
/// What the detour moves: the four pushes and the `sub`, eight bytes.
const APPLY_DISPLACED: usize = 8;
/// The settings manager's setter: `push r14; push rsi; push rdi; push rbx;
/// sub rsp,28h; mov rdi,r9`. Its arguments: the manager, the group's id,
/// the setting's id, a pointer to the 32-bit value.
const SETTER: usize = 0x324_B030;
const SETTER_HEAD: [u8; 12] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x4C, 0x89, 0xCF];
/// What its detour moves: the pushes and the `sub`, nine bytes.
const SETTER_DISPLACED: usize = 9;

/// The settings kept by the manager's setter: (group, setting) to value.
type Settings = std::collections::BTreeMap<(u32, u32), u32>;

/// The settings file.
pub fn settings_file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|a| PathBuf::from(a).join("VIbe").join("title-settings.txt"))
}

/// `group.setting=value` lines (hex ids, the value decimal or `0x` hex).
fn parse_settings(text: &str) -> Settings {
    let mut out = Settings::new();
    for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()) {
        let Some((key, value)) = line.split_once('=') else { continue };
        let Some((group, setting)) = key.trim().split_once('.') else { continue };
        let hex = |t: &str| u32::from_str_radix(t.trim().trim_start_matches("0x"), 16).ok();
        let value = value.trim();
        let value = match value.strip_prefix("0x") {
            Some(h) => u32::from_str_radix(h, 16).ok(),
            None => value.parse::<i64>().ok().map(|v| v as u32),
        };
        if let (Some(g), Some(s), Some(v)) = (hex(group), hex(setting), value) {
            out.insert((g, s), v);
        }
    }
    out
}

/// The name of a setting's id, where it is known.
fn setting_name(id: u32) -> Option<&'static str> {
    crate::title_settings::SETTINGS.iter().find(|(_, i)| *i == id).map(|(n, _)| *n)
}

/// The file's text for `kept`.
fn settings_text(kept: &Settings) -> String {
    let mut out = String::from(
        "# The title's settings as last set in its menus, by the settings manager's group and setting ids \
         (VIbe_TITLE_LEVELS=1).\r\n",
    );
    for (&(g, s), &v) in kept {
        match setting_name(s) {
            Some(n) => out.push_str(&format!("{g:08x}.{s:08x}={v}  # {n}\r\n")),
            None => out.push_str(&format!("{g:08x}.{s:08x}={v}\r\n")),
        }
    }
    out
}

/// A level: its name in the title's settings, its offset in the settings
/// object (32 bits), and the highest value it takes.
struct Level {
    name: &'static str,
    offset: usize,
    max: u32,
}

const LEVELS: &[Level] = &[
    Level { name: "ambientLightingQuality", offset: 0x44, max: 7 },
    Level { name: "directionalShadowQuality", offset: 0x50, max: 3 },
    Level { name: "globalIlluminationQuality", offset: 0x58, max: 7 },
    Level { name: "hairQuality", offset: 0x60, max: 7 },
    Level { name: "lightingQuality", offset: 0x64, max: 7 },
    Level { name: "localShadowQuality", offset: 0x68, max: 3 },
    Level { name: "mirrorQuality", offset: 0x6C, max: 7 },
    Level { name: "particleQuality", offset: 0x70, max: 7 },
    Level { name: "reflectionQuality", offset: 0x74, max: 7 },
    Level { name: "taa", offset: 0x7C, max: 2 },
    Level { name: "tessellation", offset: 0x80, max: 7 },
    Level { name: "textureQuality", offset: 0x84, max: 7 },
    Level { name: "volumetricsQuality", offset: 0x88, max: 7 },
    Level { name: "waterQuality", offset: 0x8C, max: 7 },
    Level { name: "decalQuality", offset: 0xB0, max: 7 },
    Level { name: "computeScratchQuality", offset: 0xCC, max: 3 },
    Level { name: "particleLightingQuality", offset: 0x128, max: 7 },
    Level { name: "scatteringVolumeQuality", offset: 0x148, max: 7 },
    Level { name: "terrainQuality", offset: 0x16C, max: 7 },
    Level { name: "terrainShadowQuality", offset: 0x170, max: 7 },
    Level { name: "treeQuality", offset: 0x178, max: 7 },
    Level { name: "imposterQuality", offset: 0x180, max: 7 },
    Level { name: "volumetricsLightingQuality", offset: 0x190, max: 7 },
    Level { name: "volumetricsRaymarchQuality", offset: 0x194, max: 3 },
    Level { name: "waterLightingQuality", offset: 0x19C, max: 7 },
    Level { name: "waterReflectionQuality", offset: 0x1AC, max: 7 },
    Level { name: "waterRefractionQuality", offset: 0x1B0, max: 7 },
    Level { name: "waterSimulationQuality", offset: 0x1B4, max: 7 },
    Level { name: "waterTessellationQuality", offset: 0x1BC, max: 7 },
];

/// The levels, by place in [`LEVELS`]; `None` where none is kept.
type Kept = [Option<u32>; LEVELS.len()];

/// Whether the levels are to be kept.
pub fn asked() -> bool {
    std::env::var("VIbe_TITLE_LEVELS").is_ok_and(|v| v.trim() == "1")
}

/// The file.
pub fn file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|a| PathBuf::from(a).join("VIbe").join("title-levels.txt"))
}

/// `name=value` lines: the levels they give, within each one's bounds.
fn parse(text: &str) -> Kept {
    let mut kept = [None; LEVELS.len()];
    for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()) {
        let Some((name, value)) = line.split_once('=') else { continue };
        let Some(i) = LEVELS.iter().position(|l| l.name.eq_ignore_ascii_case(name.trim())) else { continue };
        if let Ok(v) = value.trim().parse::<u32>()
            && v <= LEVELS[i].max
        {
            kept[i] = Some(v);
        }
    }
    kept
}

/// The file's text for `kept`.
fn text(kept: &Kept) -> String {
    let mut out = String::from("# The title's quality levels as last chosen in its settings menu (VIbe_TITLE_LEVELS=1).\r\n");
    for (l, v) in LEVELS.iter().zip(kept) {
        if let Some(v) = v {
            out.push_str(&format!("{}={v}\r\n", l.name));
        }
    }
    out
}

/// The names and values of `kept` that differ from `old`, for the log.
fn changes(old: &Kept, kept: &Kept) -> String {
    LEVELS
        .iter()
        .zip(old.iter().zip(kept))
        .filter(|(_, (a, b))| a != b)
        .map(|(l, (a, b))| format!("{} {}->{}", l.name, a.map_or("-".into(), |v| v.to_string()), b.map_or("-".into(), |v| v.to_string())))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(windows)]
mod place {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    static GETTER_AT: AtomicUsize = AtomicUsize::new(0);
    static APPLY_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    /// The levels kept (from the file, then as recorded).
    static KEPT: Mutex<Kept> = Mutex::new([None; LEVELS.len()]);
    /// Whether any is kept: the getter's quick test.
    static ANY: AtomicBool = AtomicBool::new(false);
    static PUT_ONCE: AtomicBool = AtomicBool::new(false);

    static SETTER_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    /// The settings kept (from the file, then as the menu sets them).
    static SETTINGS: Mutex<Settings> = Mutex::new(Settings::new());
    /// The groups whose kept settings were handed to the manager in this
    /// run: each at the profile's first value of the group (a group the
    /// manager does not have yet would take nothing).
    static HANDED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

    type Getter = unsafe extern "system" fn(usize, usize, usize, usize) -> *mut u8;
    type Setter = unsafe extern "system" fn(*mut u8, u32, u32, *mut u32) -> u64;

    /// The manager's setter. Before the menu is built: the first call of a
    /// group hands the manager every kept setting of that group the profile
    /// does not, and a kept value replaces the profile's. After: what it is
    /// given is kept.
    unsafe extern "system" fn setter(manager: *mut u8, group: u32, setting: u32, value: *mut u32) -> u64 {
        // SAFETY: the title's function as it was.
        let original: Setter = unsafe { std::mem::transmute::<usize, Setter>(SETTER_ORIGINAL.load(Ordering::Acquire)) };
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        let n = CALLS.fetch_add(1, Ordering::Relaxed);
        let opened = crate::title_menu::OPENED.load(Ordering::Acquire);
        if value.is_null() || manager.is_null() {
            // SAFETY: the title's own arguments.
            return unsafe { original(manager, group, setting, value) };
        }
        // SAFETY: the title's pointer to the value, 32 bits.
        let asked = unsafe { value.read_unaligned() };
        if !opened {
            let kept = SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut mine = kept.get(&(group, setting)).copied().unwrap_or(asked);
            if n < 64 || mine != asked {
                tracing::info!(
                    "title settings: the profile sets {group:08x}.{setting:08x}{} to {asked}{}",
                    setting_name(setting).map(|n| format!(" ({n})")).unwrap_or_default(),
                    if mine != asked { format!(", the kept {mine} instead") } else { String::new() }
                );
            }
            // SAFETY: the title's own arguments, the value ours on the stack.
            let back = unsafe { original(manager, group, setting, &raw mut mine) };
            let first = {
                let mut handed = HANDED.lock().unwrap_or_else(|e| e.into_inner());
                let first = !handed.contains(&group);
                if first {
                    handed.push(group);
                }
                first
            };
            if first {
                let mut handed = 0;
                for (&(_, s), &v) in kept.range((group, 0)..=(group, u32::MAX)) {
                    if s == setting {
                        continue;
                    }
                    let mut v = v;
                    // SAFETY: the manager the title itself passed, as it calls it.
                    unsafe { original(manager, group, s, &raw mut v) };
                    handed += 1;
                }
                tracing::info!("title settings: {handed} kept settings of group {group:08x} handed to the title's settings manager");
            }
            return back;
        }
        // SAFETY: the title's own arguments.
        let back = unsafe { original(manager, group, setting, value) };
        let mut kept = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
        if kept.get(&(group, setting)) != Some(&asked) {
            let before = kept.insert((group, setting), asked);
            let text = settings_text(&kept);
            drop(kept);
            let name = setting_name(setting).map(|n| format!(" ({n})")).unwrap_or_default();
            let was = before.map_or("-".to_string(), |v| v.to_string());
            match settings_file().map(|f| (std::fs::create_dir_all(f.parent().unwrap_or(&f)), std::fs::write(&f, text), f)) {
                Some((_, Ok(()), f)) => {
                    tracing::info!("title settings: kept in {}: {group:08x}.{setting:08x}{name} {was}->{asked}", f.display())
                }
                Some((_, Err(e), f)) => tracing::warn!("title settings: {} could not be written ({e})", f.display()),
                None => tracing::warn!("title settings: no LOCALAPPDATA to keep them in"),
            }
        }
        back
    }
    type Apply = unsafe extern "system" fn(*mut u8, usize, usize, usize, usize, usize) -> u64;

    fn kept() -> Kept {
        *KEPT.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Writes the kept levels into the settings object at `object`.
    ///
    /// # Safety
    /// `object` is the title's settings object (or null).
    unsafe fn put(object: *mut u8) {
        if object.is_null() {
            return;
        }
        if !PUT_ONCE.load(Ordering::Relaxed) {
            // SAFETY: the settings object, by the caller.
            let own = unsafe { read(object) };
            tracing::info!("title levels: the title's own, before ours: {}", changes(&[None; LEVELS.len()], &own));
        }
        let kept = kept();
        for (l, v) in LEVELS.iter().zip(kept) {
            if let Some(v) = v {
                // SAFETY: a 32-bit member of the object, by the caller.
                unsafe { object.add(l.offset).cast::<u32>().write_unaligned(v) };
            }
        }
        if !PUT_ONCE.swap(true, Ordering::Relaxed) {
            tracing::info!("title levels: the kept levels put in the title's settings for the first time");
        }
    }

    /// The levels in the settings object at `object`.
    ///
    /// # Safety
    /// `object` is the title's settings object.
    unsafe fn read(object: *const u8) -> Kept {
        let mut out = [None; LEVELS.len()];
        for (i, l) in LEVELS.iter().enumerate() {
            // SAFETY: a 32-bit member of the object, by the caller.
            let v = unsafe { object.add(l.offset).cast::<u32>().read_unaligned() };
            out[i] = (v <= l.max).then_some(v);
        }
        out
    }

    /// Until the settings menu is built, the levels go into what the getter
    /// hands out.
    unsafe extern "system" fn getter(a: usize, b: usize, c: usize, d: usize) -> *mut u8 {
        // SAFETY: the title's getter, called as it is called.
        let get: Getter = unsafe { std::mem::transmute::<usize, Getter>(GETTER_AT.load(Ordering::Acquire)) };
        // SAFETY: the same.
        let object = unsafe { get(a, b, c, d) };
        if ANY.load(Ordering::Relaxed) && !crate::title_menu::OPENED.load(Ordering::Acquire) {
            // SAFETY: what the getter returns is the settings object.
            unsafe { put(object) };
        }
        object
    }

    /// Before the settings menu is built, the levels go into the object the
    /// apply function is given; after, its levels are recorded.
    unsafe extern "system" fn apply(object: *mut u8, b: usize, c: usize, d: usize, e: usize, f: usize) -> u64 {
        // SAFETY: the title's function as it was.
        let original: Apply = unsafe { std::mem::transmute::<usize, Apply>(APPLY_ORIGINAL.load(Ordering::Acquire)) };
        let opened = crate::title_menu::OPENED.load(Ordering::Acquire);
        if ANY.load(Ordering::Relaxed) && !opened {
            // SAFETY: the object the title applies.
            unsafe { put(object) };
        }
        // SAFETY: the title's own arguments; the six registers and stack
        // slots it may read are passed on as they came.
        let back = unsafe { original(object, b, c, d, e, f) };
        if opened && !object.is_null() {
            // SAFETY: the object it applied.
            let now = unsafe { read(object) };
            static APPLIES: AtomicUsize = AtomicUsize::new(0);
            if APPLIES.fetch_add(1, Ordering::Relaxed) < 8 {
                tracing::info!("title levels: applied after the menu was built: {}", changes(&[None; LEVELS.len()], &now));
            }
            let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
            if now != *kept {
                let what = changes(&kept, &now);
                *kept = now;
                ANY.store(true, Ordering::Relaxed);
                drop(kept);
                match file().map(|f| (std::fs::create_dir_all(f.parent().unwrap_or(&f)), std::fs::write(&f, text(&now)), f)) {
                    Some((_, Ok(()), f)) => tracing::info!("title levels: kept in {}: {what}", f.display()),
                    Some((_, Err(e), f)) => tracing::warn!("title levels: {} could not be written ({e}): {what}", f.display()),
                    None => tracing::warn!("title levels: no LOCALAPPDATA to keep them in: {what}"),
                }
            }
        }
        back
    }

    pub unsafe fn place(base: usize, size: usize) -> Result<usize, String> {
        if THUNK + 5 > size || GETTER + GETTER_HEAD.len() > size || APPLY + APPLY_HEAD.len() > size {
            return Err("the image is smaller than the levels' offsets".into());
        }
        // SAFETY: the image's mapped code.
        let same = unsafe {
            std::slice::from_raw_parts((base + THUNK) as *const u8, 5) == THUNK_BYTES
                && std::slice::from_raw_parts((base + GETTER) as *const u8, GETTER_HEAD.len()) == GETTER_HEAD
                && std::slice::from_raw_parts((base + APPLY) as *const u8, APPLY_HEAD.len()) == APPLY_HEAD
        };
        if !same {
            return Err("the settings' getter and apply are not the code these offsets are for".into());
        }
        // SAFETY: the image's mapped code.
        let setter_same = SETTER + SETTER_HEAD.len() <= size
            && unsafe { std::slice::from_raw_parts((base + SETTER) as *const u8, SETTER_HEAD.len()) } == SETTER_HEAD;
        let loaded = file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| parse(&t)).unwrap_or([None; LEVELS.len()]);
        let n = loaded.iter().flatten().count();
        *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = loaded;
        ANY.store(n > 0, Ordering::Relaxed);
        GETTER_AT.store(base + GETTER, Ordering::Release);
        // SAFETY: the apply function's first eight bytes, whole pushes and a
        // `sub`, nothing relative; the hook has room for its arguments.
        unsafe {
            crate::detour::detour(base + APPLY, &APPLY_HEAD[..APPLY_DISPLACED], &[], apply as *const () as usize, &APPLY_ORIGINAL)
                .map_err(|e| format!("the apply function: {e}"))?;
        }
        if setter_same {
            let settings = settings_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| parse_settings(&t)).unwrap_or_default();
            tracing::info!("title settings: {} kept from the last start are handed to the title's settings manager", settings.len());
            *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = settings;
            // SAFETY: the setter's first nine bytes, whole pushes and a
            // `sub`, nothing relative.
            unsafe {
                crate::detour::detour(base + SETTER, &SETTER_HEAD[..SETTER_DISPLACED], &[], setter as *const () as usize, &SETTER_ORIGINAL)
                    .map_err(|e| format!("the settings manager's setter: {e}"))?;
            }
        } else {
            tracing::warn!("title settings: the settings manager's setter is not the code its offset is for; only the levels are kept");
        }
        let thunk = base + THUNK;
        // SAFETY: a page of ours near the image; then the thunk's one jump.
        unsafe {
            let relay = crate::title_menu::place::relay(thunk, getter as *const () as usize)?;
            let rel = i32::try_from(relay as i64 - (thunk + 5) as i64).map_err(|_| "the relay is out of reach".to_string())?;
            let mut jump = [0xE9u8, 0, 0, 0, 0];
            jump[1..].copy_from_slice(&rel.to_le_bytes());
            crate::title_menu::place::write_code(thunk, &jump)?;
        }
        Ok(n)
    }
}

/// Keeps the title's quality levels from one start to the next, for the
/// title mapped at `base` (`size` bytes) from the executable whose BLAKE3 is
/// `hash` (hex). `Ok(None)`: not asked for; `Ok(Some(n))`: placed, with `n`
/// levels kept from before. `Err`: not this build, or a site differs;
/// nothing is changed then.
///
/// # Safety
///
/// `base` is the start of the mapped image of that executable, which stays
/// mapped while the title runs, and none of its code has run yet.
#[cfg(windows)]
pub unsafe fn start(base: usize, size: usize, hash: &str) -> Result<Option<usize>, String> {
    if !asked() {
        return Ok(None);
    }
    if crate::build_key(hash) != BUILD {
        return Err("no offsets of the title's settings for this build".into());
    }
    // SAFETY: by the caller's contract.
    unsafe { place::place(base, size) }.map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_within_bounds_and_written_back_the_same() {
        let kept = parse("# x\ndirectionalShadowQuality=1\nWATERQUALITY = 0\ntaa=9\nnot_a_level=1\nlocalShadowQuality=x\n");
        let at = |n: &str| LEVELS.iter().position(|l| l.name == n).unwrap();
        assert_eq!(kept[at("directionalShadowQuality")], Some(1));
        assert_eq!(kept[at("waterQuality")], Some(0));
        assert_eq!(kept[at("taa")], None, "over its bound");
        assert_eq!(kept.iter().flatten().count(), 2);
        assert_eq!(parse(&text(&kept)), kept);
    }

    #[test]
    fn levels_lie_apart_and_say_what_changed() {
        let mut offsets: Vec<usize> = LEVELS.iter().map(|l| l.offset).collect();
        offsets.sort();
        assert!(offsets.windows(2).all(|w| w[1] >= w[0] + 4));
        let mut a = [None; LEVELS.len()];
        let mut b = a;
        b[1] = Some(0);
        assert_eq!(changes(&a, &b), "directionalShadowQuality -->0");
        a[1] = Some(3);
        assert_eq!(changes(&a, &b), "directionalShadowQuality 3->0");
    }

    #[test]
    fn settings_are_read_and_written_back_the_same() {
        let kept = parse_settings("# x\n0000abcd.067845d0=2  # graphicsDirectionalShadowQuality\n1.2=0x10\nbad=1\n3.4=-1\n");
        assert_eq!(kept.get(&(0xabcd, 0x0678_45d0)), Some(&2));
        assert_eq!(kept.get(&(1, 2)), Some(&16));
        assert_eq!(kept.get(&(3, 4)), Some(&u32::MAX));
        assert_eq!(kept.len(), 3);
        assert_eq!(parse_settings(&settings_text(&kept)), kept);
        assert!(settings_text(&kept).contains("graphicsDirectionalShadowQuality"));
    }

    #[test]
    fn the_setter_head_is_whole_instructions() {
        // push r14 (2), push rsi, push rdi, push rbx (1 each), sub rsp,28h (4).
        assert_eq!(SETTER_DISPLACED, 2 + 1 + 1 + 1 + 4);
        assert_eq!(&SETTER_HEAD[SETTER_DISPLACED..], &[0x4C, 0x89, 0xCF]);
    }

    #[test]
    fn the_thunk_jumps_to_the_getter() {
        let rel = i32::from_le_bytes(THUNK_BYTES[1..5].try_into().unwrap());
        assert_eq!((THUNK + 5) as i64 + rel as i64, GETTER as i64);
    }
}
