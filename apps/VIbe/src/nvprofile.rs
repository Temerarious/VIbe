//! `VIbe nv-profile`: NVIDIA's shader heap for the title, through the
//! driver's own profiles.
//!
//! Ported from a VTLE build, which has it from another
//! (`nvprofile.rs`, GPL-3.0-or-later); credit to the VTLE Project teams.
//!
//! The driver keeps the compiled code of every pipeline in a heap of 512 MiB
//! by default. The title makes thousands of pipelines, and that build's notes name
//! a full heap as a cause of the card being removed (`0x887A0005`,
//! `0x887A0006`). The driver's setting `0x001ABC0F` is the heap's size; this
//! writes 1024 or 2048 MiB of it into a profile of ours that holds the
//! program, as NVIDIA Profile Inspector does by hand. Reading needs no
//! rights; writing needs an administrator prompt. The change stays in the
//! driver until `--remove`.

use std::ffi::c_void;

use anyhow::{Context, Result, bail};

/// The driver setting: the size of the shader heap, in bytes (a DWORD).
pub const SHADER_HEAP_SETTING: u32 = 0x001A_BC0F;
/// Our profile's name.
pub const PROFILE: &str = "VIbe (shader heap)";
/// The sizes offered, MiB.
pub const SIZES_MB: [u32; 2] = [1024, 2048];
/// The program's name when nothing else says it.
const PROGRAM: &str = "VIbe.exe";

const UNICODE_LEN: usize = 2048;
type Unicode = [u16; UNICODE_LEN];

const OK: i32 = 0;
const SETTING_NOT_FOUND: i32 = -160;
const PROFILE_NOT_FOUND: i32 = -163;
const EXECUTABLE_NOT_FOUND: i32 = -166;
const INVALID_USER_PRIVILEGE: i32 = -137;

const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

/// What a refused write of the driver's settings says to the user: NvAPI
/// answers [`INVALID_USER_PRIVILEGE`] outside an administrator prompt, and
/// depending on the driver it does so already at the first write (setting,
/// profile, application), not only when the session is saved.
fn write_failed(call: &str, status: i32) -> anyhow::Error {
    if status == INVALID_USER_PRIVILEGE {
        anyhow::anyhow!(
            "{call}: the driver refused the change ({status}): run this from an administrator prompt (right-click Terminal or \
             PowerShell, Run as administrator)"
        )
    } else {
        anyhow::anyhow!("{call} failed ({status})")
    }
}

const fn version<T>(v: u32) -> u32 {
    size_of::<T>() as u32 | (v << 16)
}

#[repr(C)]
struct Profile {
    version: u32,
    name: Unicode,
    gpu_support: u32,
    is_predefined: u32,
    num_apps: u32,
    num_settings: u32,
}

#[repr(C)]
struct Application {
    version: u32,
    is_predefined: u32,
    app_name: Unicode,
    friendly_name: Unicode,
    launcher: Unicode,
}

#[repr(C)]
struct Setting {
    version: u32,
    name: Unicode,
    id: u32,
    kind: u32,
    location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: [u8; 4100],
    current: [u8; 4100],
}

const _: () = assert!(size_of::<Profile>() == 4116);
const _: () = assert!(size_of::<Application>() == 12296);
const _: () = assert!(size_of::<Setting>() == 12320);

fn unicode(s: &str) -> Box<Unicode> {
    let mut out = Box::new([0u16; UNICODE_LEN]);
    for (slot, unit) in out.iter_mut().take(UNICODE_LEN - 1).zip(s.encode_utf16()) {
        *slot = unit;
    }
    out
}

fn from_unicode(s: &Unicode) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

fn zeroed<T>() -> Box<T> {
    // SAFETY: every structure here is plain integers and arrays of them; all zero is valid.
    unsafe { Box::new(std::mem::zeroed()) }
}

pub fn bytes_of(mb: u32) -> u32 {
    mb << 20
}

/// This program's file name.
pub fn own_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| PROGRAM.to_owned())
}

/// The programs the heap is set for: `VIbe.exe`, this program under the
/// name it has, and those asked for; each once, with `.exe`, without a path.
pub fn exe_names(own: Option<&str>, extra: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let candidates = std::iter::once(PROGRAM).chain(own).chain(extra.iter().map(String::as_str));
    for name in candidates {
        let name = name.rsplit(['\\', '/']).next().unwrap_or(name).trim();
        if name.is_empty() {
            continue;
        }
        let name = if name.to_ascii_lowercase().ends_with(".exe") { name.to_owned() } else { format!("{name}.exe") };
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    names
}

type Session = *mut c_void;
type Handle = *mut c_void;

type CreateSession = unsafe extern "C" fn(*mut Session) -> i32;
type OfSession = unsafe extern "C" fn(Session) -> i32;
type FindProfile = unsafe extern "C" fn(Session, *const u16, *mut Handle) -> i32;
type CreateProfile = unsafe extern "C" fn(Session, *mut Profile, *mut Handle) -> i32;
type DeleteProfile = unsafe extern "C" fn(Session, Handle) -> i32;
type CreateApplication = unsafe extern "C" fn(Session, Handle, *mut Application) -> i32;
type FindApplication = unsafe extern "C" fn(Session, *const u16, *mut Handle, *mut Application) -> i32;
type SetSetting = unsafe extern "C" fn(Session, Handle, *mut Setting) -> i32;
type GetSetting = unsafe extern "C" fn(Session, Handle, u32, *mut Setting) -> i32;
type GetProfileInfo = unsafe extern "C" fn(Session, Handle, *mut Profile) -> i32;

struct Api {
    create_session: CreateSession,
    destroy_session: OfSession,
    load_settings: OfSession,
    save_settings: OfSession,
    find_profile: FindProfile,
    create_profile: CreateProfile,
    delete_profile: DeleteProfile,
    create_application: CreateApplication,
    find_application: FindApplication,
    set_setting: SetSetting,
    get_setting: GetSetting,
    get_profile_info: GetProfileInfo,
}

impl Api {
    fn load() -> Result<Self> {
        let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        // SAFETY: a null-terminated name; the driver's library is looked for
        // in the system's folder only.
        let module = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if module.is_null() {
            bail!("nvapi64.dll is not on this PC: no NVIDIA driver, nothing to do");
        }
        // SAFETY: the module was loaded above; the name is null-terminated.
        let query = unsafe { GetProcAddress(module, c"nvapi_QueryInterface".as_ptr().cast()) };
        if query.is_null() {
            bail!("nvapi64.dll has no nvapi_QueryInterface");
        }
        // SAFETY: NvAPI's one export: an interface id in, a function out.
        let query: unsafe extern "C" fn(u32) -> *mut c_void = unsafe { std::mem::transmute(query) };
        let get = |id: u32, what: &str| -> Result<*mut c_void> {
            // SAFETY: as NvAPI's own headers call it.
            let f = unsafe { query(id) };
            if f.is_null() { bail!("this NVIDIA driver does not give {what}") } else { Ok(f) }
        };
        let initialize = get(0x0150_E828, "NvAPI_Initialize")?;
        // SAFETY: NvAPI_Initialize takes nothing and answers a status.
        let status = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> i32>(initialize)() };
        if status != OK {
            bail!("NvAPI_Initialize failed ({status}): no NVIDIA card in use?");
        }
        // SAFETY: each id is the function of that name in NvAPI's headers,
        // with that signature; none is null (`get`).
        unsafe {
            Ok(Self {
                create_session: std::mem::transmute::<*mut c_void, CreateSession>(get(0x0694_D52E, "NvAPI_DRS_CreateSession")?),
                destroy_session: std::mem::transmute::<*mut c_void, OfSession>(get(0xDAD9_CFF8, "NvAPI_DRS_DestroySession")?),
                load_settings: std::mem::transmute::<*mut c_void, OfSession>(get(0x375D_BD6B, "NvAPI_DRS_LoadSettings")?),
                save_settings: std::mem::transmute::<*mut c_void, OfSession>(get(0xFCBC_7E14, "NvAPI_DRS_SaveSettings")?),
                find_profile: std::mem::transmute::<*mut c_void, FindProfile>(get(0x7E4A_9A0B, "NvAPI_DRS_FindProfileByName")?),
                create_profile: std::mem::transmute::<*mut c_void, CreateProfile>(get(0xCC17_6068, "NvAPI_DRS_CreateProfile")?),
                delete_profile: std::mem::transmute::<*mut c_void, DeleteProfile>(get(0x1709_3206, "NvAPI_DRS_DeleteProfile")?),
                create_application: std::mem::transmute::<*mut c_void, CreateApplication>(get(
                    0x4347_A9DE,
                    "NvAPI_DRS_CreateApplication",
                )?),
                find_application: std::mem::transmute::<*mut c_void, FindApplication>(get(
                    0xEEE5_66B2,
                    "NvAPI_DRS_FindApplicationByName",
                )?),
                set_setting: std::mem::transmute::<*mut c_void, SetSetting>(get(0x577D_D202, "NvAPI_DRS_SetSetting")?),
                get_setting: std::mem::transmute::<*mut c_void, GetSetting>(get(0x73BF_8338, "NvAPI_DRS_GetSetting")?),
                get_profile_info: std::mem::transmute::<*mut c_void, GetProfileInfo>(get(0x61CD_6FD6, "NvAPI_DRS_GetProfileInfo")?),
            })
        }
    }
}

/// A session of the driver's settings, loaded. Every call below hands the
/// driver this session, handles it gave us in it, and structures of the
/// sizes its headers have (asserted above).
struct Drs {
    api: Api,
    session: Session,
}

impl Drs {
    fn open() -> Result<Self> {
        let api = Api::load()?;
        let mut session: Session = std::ptr::null_mut();
        // SAFETY: the driver writes the new session into `session`.
        let status = unsafe { (api.create_session)(&mut session) };
        if status != OK {
            bail!("NvAPI_DRS_CreateSession failed ({status})");
        }
        let drs = Self { api, session };
        // SAFETY: the session made above.
        let status = unsafe { (drs.api.load_settings)(drs.session) };
        if status != OK {
            bail!("NvAPI_DRS_LoadSettings failed ({status})");
        }
        Ok(drs)
    }

    fn find_profile(&self, name: &str) -> Result<Option<Handle>> {
        let name = unicode(name);
        let mut handle: Handle = std::ptr::null_mut();
        // SAFETY: see [`Drs`]; the name is a whole NvAPI string.
        match unsafe { (self.api.find_profile)(self.session, name.as_ptr(), &mut handle) } {
            OK => Ok(Some(handle)),
            PROFILE_NOT_FOUND => Ok(None),
            status => bail!("NvAPI_DRS_FindProfileByName failed ({status})"),
        }
    }

    fn profile_of(&self, exe: &str) -> Result<Option<(Handle, String)>> {
        let name = unicode(exe);
        let mut handle: Handle = std::ptr::null_mut();
        let mut app = zeroed::<Application>();
        app.version = version::<Application>(1);
        // SAFETY: see [`Drs`].
        match unsafe { (self.api.find_application)(self.session, name.as_ptr(), &mut handle, &mut *app) } {
            OK => Ok(Some((handle, self.profile_name(handle)?))),
            EXECUTABLE_NOT_FOUND => Ok(None),
            status => bail!("NvAPI_DRS_FindApplicationByName({exe}) failed ({status})"),
        }
    }

    fn profile_name(&self, handle: Handle) -> Result<String> {
        let mut info = zeroed::<Profile>();
        info.version = version::<Profile>(1);
        // SAFETY: see [`Drs`].
        let status = unsafe { (self.api.get_profile_info)(self.session, handle, &mut *info) };
        if status != OK {
            bail!("NvAPI_DRS_GetProfileInfo failed ({status})");
        }
        Ok(from_unicode(&info.name))
    }

    fn heap(&self, profile: Handle) -> Result<Option<u32>> {
        let mut setting = zeroed::<Setting>();
        setting.version = version::<Setting>(1);
        // SAFETY: see [`Drs`].
        match unsafe { (self.api.get_setting)(self.session, profile, SHADER_HEAP_SETTING, &mut *setting) } {
            OK => Ok(Some(u32::from_le_bytes(setting.current[..4].try_into().context("4 bytes")?))),
            SETTING_NOT_FOUND => Ok(None),
            status => bail!("NvAPI_DRS_GetSetting failed ({status})"),
        }
    }

    fn set_heap(&self, profile: Handle, bytes: u32) -> Result<()> {
        let mut setting = zeroed::<Setting>();
        setting.version = version::<Setting>(1);
        setting.id = SHADER_HEAP_SETTING;
        setting.kind = 0; // NVDRS_DWORD_TYPE
        setting.current[..4].copy_from_slice(&bytes.to_le_bytes());
        // SAFETY: see [`Drs`].
        let status = unsafe { (self.api.set_setting)(self.session, profile, &mut *setting) };
        if status != OK {
            return Err(write_failed("NvAPI_DRS_SetSetting", status));
        }
        Ok(())
    }

    fn create_profile(&self, name: &str) -> Result<Handle> {
        let mut profile = zeroed::<Profile>();
        profile.version = version::<Profile>(1);
        profile.name = *unicode(name);
        let mut handle: Handle = std::ptr::null_mut();
        // SAFETY: see [`Drs`].
        let status = unsafe { (self.api.create_profile)(self.session, &mut *profile, &mut handle) };
        if status != OK {
            return Err(write_failed("NvAPI_DRS_CreateProfile", status));
        }
        Ok(handle)
    }

    fn add_app(&self, profile: Handle, exe: &str) -> Result<()> {
        let mut app = zeroed::<Application>();
        app.version = version::<Application>(1);
        app.app_name = *unicode(exe);
        app.friendly_name = *unicode(exe);
        // SAFETY: see [`Drs`].
        let status = unsafe { (self.api.create_application)(self.session, profile, &mut *app) };
        if status != OK {
            let call = format!("NvAPI_DRS_CreateApplication({exe})");
            return Err(write_failed(&call, status));
        }
        Ok(())
    }

    fn delete_profile(&self, profile: Handle) -> Result<()> {
        // SAFETY: see [`Drs`].
        let status = unsafe { (self.api.delete_profile)(self.session, profile) };
        if status != OK {
            return Err(write_failed("NvAPI_DRS_DeleteProfile", status));
        }
        Ok(())
    }

    fn save(&self) -> Result<()> {
        // SAFETY: see [`Drs`].
        match unsafe { (self.api.save_settings)(self.session) } {
            OK => Ok(()),
            status => Err(write_failed("NvAPI_DRS_SaveSettings", status)),
        }
    }
}

impl Drop for Drs {
    fn drop(&mut self) {
        // SAFETY: the session this made, not used after.
        unsafe { (self.api.destroy_session)(self.session) };
    }
}

fn describe(value: Option<u32>) -> String {
    match value {
        Some(bytes) => format!("{} MiB (0x{bytes:08X})", bytes >> 20),
        None => "not set (the driver's 512 MiB)".to_owned(),
    }
}

/// What the driver has for one program, as the launcher reads it.
fn status_line(exe: &str, found: Option<(&str, Option<u32>)>) -> String {
    match found {
        Some((name, heap)) => format!("{exe}: profile \"{name}\", shader heap {}", describe(heap)),
        None => format!("{exe}: in no profile, shader heap not set (the driver's 512 MiB)"),
    }
}

/// Says what the driver has for each program. Changes nothing.
pub fn status(exes: &[String]) -> Result<()> {
    let drs = Drs::open()?;
    for exe in exes {
        let line = match drs.profile_of(exe)? {
            Some((handle, name)) => status_line(exe, Some((&name, drs.heap(handle)?))),
            None => status_line(exe, None),
        };
        println!("{line}");
    }
    Ok(())
}

/// Sets the heap to `mb` MiB for each program: in our profile, or in the
/// profile a program is in already.
pub fn install(mb: u32, exes: &[String]) -> Result<()> {
    if !SIZES_MB.contains(&mb) {
        bail!("--mb {mb}: use 1024 or 2048");
    }
    let bytes = bytes_of(mb);
    let drs = Drs::open()?;
    let ours = match drs.find_profile(PROFILE)? {
        Some(handle) => handle,
        None => drs.create_profile(PROFILE)?,
    };
    drs.set_heap(ours, bytes)?;
    for exe in exes {
        match drs.profile_of(exe)? {
            Some((_, name)) if name == PROFILE => println!("{exe}: already in \"{PROFILE}\""),
            Some((handle, name)) => {
                drs.set_heap(handle, bytes)?;
                println!("{exe}: is in the profile \"{name}\"; the shader heap is set there (--remove will not undo that one)");
            }
            None => {
                drs.add_app(ours, exe)?;
                println!("{exe}: added to \"{PROFILE}\"");
            }
        }
    }
    drs.save()?;
    println!("shader heap set to {mb} MiB. Start the title again for it to apply; `VIbe nv-profile --remove` takes it away.");
    Ok(())
}

/// Takes our profile away: the driver's own 512 MiB again.
pub fn remove() -> Result<()> {
    let drs = Drs::open()?;
    match drs.find_profile(PROFILE)? {
        Some(handle) => {
            drs.delete_profile(handle)?;
            drs.save()?;
            println!("removed the profile \"{PROFILE}\"; the driver's own settings apply again");
        }
        None => println!("there is no profile \"{PROFILE}\": nothing to remove"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_write_asks_for_an_administrator_prompt() {
        let refused = write_failed("NvAPI_DRS_SetSetting", INVALID_USER_PRIVILEGE).to_string();
        assert!(refused.contains("administrator prompt"), "{refused}");
        assert!(refused.starts_with("NvAPI_DRS_SetSetting"), "{refused}");
        let other = write_failed("NvAPI_DRS_SetSetting", SETTING_NOT_FOUND).to_string();
        assert_eq!(other, "NvAPI_DRS_SetSetting failed (-160)");
    }

    #[test]
    fn the_programs_are_named_once_with_exe_and_no_path() {
        let extra = ["C:\\games\\Other".to_owned(), "vibe.EXE".to_owned(), " ".to_owned()];
        assert_eq!(exe_names(Some("VIbe.exe"), &extra), ["VIbe.exe", "Other.exe"]);
        assert_eq!(exe_names(Some("renamed.exe"), &[]), ["VIbe.exe", "renamed.exe"]);
    }

    #[test]
    fn the_sizes_and_the_lines_are_as_the_launcher_reads_them() {
        assert_eq!(bytes_of(1024), 0x4000_0000);
        assert_eq!(bytes_of(2048), 0x8000_0000);
        assert_eq!(
            status_line("VIbe.exe", Some((PROFILE, Some(bytes_of(2048))))),
            "VIbe.exe: profile \"VIbe (shader heap)\", shader heap 2048 MiB (0x80000000)"
        );
        assert_eq!(status_line("VIbe.exe", Some(("Other", None))), "VIbe.exe: profile \"Other\", shader heap not set (the driver's 512 MiB)");
        assert_eq!(status_line("VIbe.exe", None), "VIbe.exe: in no profile, shader heap not set (the driver's 512 MiB)");
    }
}
