//! AMD's FidelityFX for a PC: `amd_fidelityfx_loader_dx12.dll` and what it loads for itself (`amd_fidelityfx_upscaler_dx12.dll`,
//! `amd_fidelityfx_framegeneration_dx12.dll`), out of the folder that whoever starts the program names (`VIbe_PC_FSR_PATH`). FSR makes pictures large
//! with it ([`super::fsr`]) and pictures between the engine's ([`crate::render`]'s `fsrfg`).
//!
//! Nothing of it is part of this program: it is loaded by its whole path and called through its five functions, whose public interface is that of the
//! SDK's headers (`ffx_api.h`, `ffx_api_dx12.h`). Each takes a chain of descriptions, headed by what they are of and where the next one is. The loader
//! takes the newest version of an effect that the card has.
//!
//! Taken from another port under the GPL-3.0-or-later.
use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

/// Who starts the program names the folder with this.
pub(crate) const FOLDER: &str = "VIbe_PC_FSR_PATH";
const LOADER: &str = "amd_fidelityfx_loader_dx12.dll";
/// What the loader needs for each effect.
pub(crate) const UPSCALES: &str = "amd_fidelityfx_upscaler_dx12.dll";
pub(crate) const GENERATES: &str = "amd_fidelityfx_framegeneration_dx12.dll";

pub(crate) const DONE: u32 = 0;

/// What a description is of.
const BACKEND: u64 = 2;
const VERSIONS: u64 = 4;
const VERSION_OF: u64 = 6;

/// How a texture is where the card comes to the call (`FfxApiResourceState`); it is left so.
pub(crate) const WRITTEN: u32 = 1 << 1;
pub(crate) const READ: u32 = 1 << 2;

/// `FfxApiResource`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Resource {
    resource: *mut c_void,
    /// Kind, format, width, height, depth, levels, flags, use.
    description: [u32; 8],
    state: u32,
}
const _: () = assert!(size_of::<Resource>() == 0x30);

impl Resource {
    pub(crate) const NONE: Resource = Resource { resource: std::ptr::null_mut(), description: [0; 8], state: 0 };

    /// A texture in two dimensions, whose texels are `format`'s if that is one (a texture may have been made without one).
    pub(crate) fn of(texture: &ID3D12Resource, format: DXGI_FORMAT, state: u32) -> Resource {
        // SAFETY: a plain question.
        let desc = unsafe { texture.GetDesc() };
        let named = match surface(format) {
            0 => surface(desc.Format),
            named => named,
        };
        let mut used = match desc.Format {
            DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_D32_FLOAT => 1 << 2,
            DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => 1 << 2 | 1 << 5,
            _ => 0,
        };
        if desc.Flags.contains(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS) {
            used |= 1 << 1;
        }
        let description = [2, named, desc.Width as u32, desc.Height, desc.DepthOrArraySize.into(), desc.MipLevels.into(), 0, used];
        Resource { resource: texture.as_raw(), description, state }
    }
}

/// `FfxApiSurfaceFormat` for one of DXGI's formats; nought: it has none.
pub(crate) fn surface(format: DXGI_FORMAT) -> u32 {
    match format {
        DXGI_FORMAT_R32G32B32A32_TYPELESS => 1,
        DXGI_FORMAT_R32G32B32A32_UINT => 2,
        DXGI_FORMAT_R32G32B32A32_FLOAT => 3,
        DXGI_FORMAT_R16G16B16A16_FLOAT => 4,
        DXGI_FORMAT_R32G32_FLOAT => 6,
        DXGI_FORMAT_R8_UINT => 7,
        DXGI_FORMAT_R32_UINT => 8,
        DXGI_FORMAT_R8G8B8A8_TYPELESS => 9,
        DXGI_FORMAT_R8G8B8A8_UNORM => 10,
        DXGI_FORMAT_R8G8B8A8_SNORM => 11,
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => 12,
        DXGI_FORMAT_B8G8R8A8_TYPELESS => 13,
        DXGI_FORMAT_B8G8R8A8_UNORM => 14,
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => 15,
        DXGI_FORMAT_R11G11B10_FLOAT => 16,
        DXGI_FORMAT_R10G10B10A2_UNORM => 17,
        DXGI_FORMAT_R16G16_FLOAT => 18,
        DXGI_FORMAT_R16G16_UINT => 19,
        DXGI_FORMAT_R16_FLOAT => 21,
        DXGI_FORMAT_R16_UINT => 22,
        DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_UNORM => 23,
        DXGI_FORMAT_R16_SNORM => 24,
        DXGI_FORMAT_R8_UNORM => 25,
        DXGI_FORMAT_R8G8_UNORM => 26,
        DXGI_FORMAT_R8G8_UINT => 27,
        DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT | DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_FLOAT => 28,
        DXGI_FORMAT_R9G9B9E5_SHAREDEXP => 29,
        DXGI_FORMAT_R16G16B16A16_TYPELESS => 30,
        DXGI_FORMAT_R32G32_TYPELESS => 31,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => 32,
        DXGI_FORMAT_R16G16_TYPELESS => 33,
        DXGI_FORMAT_R16_TYPELESS => 34,
        DXGI_FORMAT_R8_TYPELESS => 35,
        DXGI_FORMAT_R8G8_TYPELESS => 36,
        DXGI_FORMAT_R32_TYPELESS => 37,
        DXGI_FORMAT_R8_SNORM => 39,
        _ => 0,
    }
}

/// What every description begins with (`ffxApiHeader`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Header {
    pub(crate) of: u64,
    pub(crate) next: *mut Header,
}

impl Header {
    pub(crate) const fn new(of: u64) -> Header {
        Header { of, next: std::ptr::null_mut() }
    }
}

/// `ffxCreateBackendDX12Desc`: the device an effect is for.
#[repr(C)]
pub(crate) struct Backend {
    pub(crate) header: Header,
    device: *mut c_void,
}

impl Backend {
    pub(crate) fn of(device: &ID3D12Device) -> Backend {
        Backend { header: Header::new(BACKEND), device: device.as_raw() }
    }
}

/// `ffxQueryDescGetVersions`.
#[repr(C)]
struct Versions {
    header: Header,
    of: u64,
    device: *mut c_void,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const u8,
}

/// `ffxQueryGetProviderVersion`.
#[repr(C)]
struct VersionOf {
    header: Header,
    id: u64,
    name: *const u8,
}

pub(crate) type Context = *mut c_void;

/// Its five functions. A context is for one caller at a time.
pub(crate) struct Api {
    pub(crate) create: unsafe extern "C" fn(*mut Context, *mut Header, *const c_void) -> u32,
    pub(crate) destroy: unsafe extern "C" fn(*mut Context, *const c_void) -> u32,
    pub(crate) configure: unsafe extern "C" fn(*mut Context, *const Header) -> u32,
    pub(crate) query: unsafe extern "C" fn(*mut Context, *mut Header) -> u32,
    pub(crate) dispatch: unsafe extern "C" fn(*mut Context, *const Header) -> u32,
}

/// The folder that `name` names in the environment, if all of `files` are in it.
pub(crate) fn folder_with(name: &str, files: &[&str]) -> Result<PathBuf, String> {
    let folder = std::env::var_os(name).filter(|p| !p.is_empty()).ok_or_else(|| format!("nobody says where its files are ({name})"))?;
    let folder = std::path::absolute(folder).map_err(|e| format!("{name}: {e}"))?;
    match files.iter().find(|file| !folder.join(file).is_file()) {
        None => Ok(folder),
        Some(file) => Err(format!("there is no {file} in {}", folder.display())),
    }
}

/// Whether its files for an effect are there. (Nothing is loaded for that.)
pub(crate) fn there(effect: &str) -> bool {
    folder_with(FOLDER, &[LOADER, effect]).is_ok()
}

/// Loads a library by its whole path. What it needs besides is looked for in its own folder first.
pub(crate) fn library(path: &Path) -> Result<usize, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a whole path that ends; the library stays for good.
    let module = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() { Err(format!("{} is not loaded ({})", path.display(), std::io::Error::last_os_error())) } else { Ok(module as usize) }
}

/// Where a library has a function.
pub(crate) fn function(module: usize, name: &CStr) -> Result<usize, String> {
    use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
    // SAFETY: a library that is loaded, and a name that ends.
    unsafe { GetProcAddress(module as _, name.as_ptr().cast()) }.map(|f| f as usize).ok_or_else(|| format!("it has no {}", name.to_string_lossy()))
}

/// Its functions, loaded with the first who wants them for an effect.
pub(crate) fn api(effect: &str) -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    let folder = folder_with(FOLDER, &[LOADER, effect])?;
    let load = || {
        // (The loader looks for these by their names: they are there before it does, from this folder and no other.)
        for effect in [UPSCALES, GENERATES].map(|name| folder.join(name)).iter().filter(|path| path.is_file()) {
            library(effect)?;
        }
        let at = library(&folder.join(LOADER))?;
        // SAFETY: its functions, which are of these kinds (`ffx_api.h`).
        unsafe {
            Ok(Api {
                create: std::mem::transmute::<usize, unsafe extern "C" fn(*mut Context, *mut Header, *const c_void) -> u32>(function(at, c"ffxCreateContext")?),
                destroy: std::mem::transmute::<usize, unsafe extern "C" fn(*mut Context, *const c_void) -> u32>(function(at, c"ffxDestroyContext")?),
                configure: std::mem::transmute::<usize, unsafe extern "C" fn(*mut Context, *const Header) -> u32>(function(at, c"ffxConfigure")?),
                query: std::mem::transmute::<usize, unsafe extern "C" fn(*mut Context, *mut Header) -> u32>(function(at, c"ffxQuery")?),
                dispatch: std::mem::transmute::<usize, unsafe extern "C" fn(*mut Context, *const Header) -> u32>(function(at, c"ffxDispatch")?),
            })
        }
    };
    API.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// Whether the device went. It is not called then: it makes objects of the device, and does not look whether it got them.
pub(crate) fn gone(device: &ID3D12Device) -> bool {
    // SAFETY: a plain question.
    unsafe { device.GetDeviceRemovedReason() }.is_err()
}

/// A text of its own.
fn text(at: *const u8) -> String {
    // SAFETY: it ends, and stays.
    if at.is_null() { "?".into() } else { unsafe { CStr::from_ptr(at.cast()) }.to_string_lossy().into_owned() }
}

/// The versions it has of an effect on this card, the newest first. `made_by`: what the description is of that makes one.
pub(crate) fn versions(api: &Api, device: &ID3D12Device, made_by: u64) -> Vec<String> {
    let (mut count, null) = (0u64, std::ptr::null_mut());
    let mut q = Versions { header: Header::new(VERSIONS), of: made_by, device: device.as_raw(), count: &mut count, ids: null, names: null.cast() };
    // SAFETY: a question without a context; it writes how many there are.
    if gone(device) || unsafe { (api.query)(null.cast(), &mut q.header) } != DONE || count == 0 {
        return Vec::new();
    }
    let (mut ids, mut names) = (vec![0u64; count as usize], vec![std::ptr::null::<u8>(); count as usize]);
    (q.ids, q.names) = (ids.as_mut_ptr(), names.as_mut_ptr());
    // SAFETY: as before, with room for as many as it said.
    if unsafe { (api.query)(null.cast(), &mut q.header) } != DONE {
        return Vec::new();
    }
    names.into_iter().map(text).collect()
}

/// The version that a context is of.
pub(crate) fn version(api: &Api, context: &mut Context) -> String {
    let mut q = VersionOf { header: Header::new(VERSION_OF), id: 0, name: std::ptr::null() };
    // SAFETY: a context of its own; it writes where the name is.
    if unsafe { (api.query)(context, &mut q.header) } == DONE { text(q.name) } else { "?".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_counts_only_with_all_it_needs() {
        let folder = std::env::temp_dir().join(format!("VIbe-ffx-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.dll"), "").unwrap();
        // (A name of this test's only: nobody else reads it.)
        let name = "VIbe_PC_TEST_FOLDER";
        assert!(folder_with(name, &["a.dll"]).unwrap_err().contains(name));
        // SAFETY: a variable that only this test looks at.
        unsafe { std::env::set_var(name, &folder) };
        assert_eq!(folder_with(name, &["a.dll"]).as_deref(), Ok(&*folder));
        assert!(folder_with(name, &["a.dll", "b.dll"]).unwrap_err().contains("no b.dll"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_library_is_told_formats_by_its_own_numbers() {
        assert_eq!([10, 28, 24, 34, 40, 41, 39].map(|f| surface(DXGI_FORMAT(f))), [4, 10, 17, 18, 28, 28, 37]);
        assert_eq!(surface(DXGI_FORMAT_BC1_UNORM), 0);
    }
}
