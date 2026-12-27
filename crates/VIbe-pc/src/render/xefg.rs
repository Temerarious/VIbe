//! Intel's XeSS frame generation: `libxess_fg.dll` and `libxell.dll`, out of the folder that whoever starts the program names (`VIbe_PC_XESS_PATH`).
//!
//! It is a chain of window buffers: Intel's stands in the place of DXGI's ([`Intel::chain`]), and with each present it makes the frames between and
//! shows all of them at its own pace. It wants Intel's XeLL beside it, which holds a frame back until the card can take it and is told where each
//! begins and ends, under the number the present has too. A frame's depth and motion, its picture without the interface and its camera are named to it
//! in the list that draws into the window's buffer ([`Intel::frame`]). On other cards than Intel's it makes one frame to each of the engine's.
//!
//! Taken from another port under the GPL-3.0-or-later.
use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{GUID, Interface};

use super::framegen::{self, Inputs};
use super::generator::{self, Maker};
use crate::upscaler::{ffx::{folder_with, function, library}, xess::FOLDER};

const FILES: [&str; 2] = ["libxess_fg.dll", "libxell.dll"];

type Handle = *mut c_void;

/// `xefg_swapchain_init_flags_t`.
const NEAR_IS_ONE: u32 = 1;
const MOTION_OF_OUTPUT: u32 = 1 << 2;
const MOTION_WITH_JITTER: u32 = 1 << 4;
/// What a texture is to it.
const BARE: u32 = 0;
const DEPTH: u32 = 1;
const MOTION: u32 = 2;
/// A texture is only named for the list it is named in.
const ONLY_NOW: u32 = 1;
/// The interface is what the window's buffer has more than the picture without it.
const FROM_BARE: u32 = 4;
/// XeLL's marks: where a frame's simulation, its submission and its present begin and end.
const SIMULATION: [u32; 2] = [0, 1];
const SUBMISSION: [u32; 2] = [2, 3];
const PRESENT: [u32; 2] = [4, 5];

/// So many frames one after the other that it did not make: it is not asked any more.
const TOO_MANY: u32 = 30;

/// `xefg_swapchain_d3d12_init_params_t`.
#[repr(C)]
struct Init {
    chain: *mut c_void,
    flags: u32,
    most: u32,
    nodes: [u32; 2],
    /// Heaps of ours for its own buffers and textures, and a library of pipelines: none.
    heaps: [u64; 4],
    pipelines: *mut c_void,
    interface: u32,
}

/// `xefg_swapchain_d3d12_resource_data_t`.
#[repr(C)]
struct Named {
    what: u32,
    until: u32,
    at: [u32; 2],
    size: [u32; 2],
    resource: *mut c_void,
    state: i32,
}

/// `xefg_swapchain_frame_constant_data_t`.
#[repr(C)]
struct Constants {
    view: [[f32; 4]; 4],
    projection: [[f32; 4]; 4],
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    anew: u32,
    milliseconds: f32,
}

/// `xefg_swapchain_present_status_t`.
#[repr(C)]
#[derive(Default)]
struct Status {
    shown: u32,
    said: i32,
    on: u32,
}

/// `xefg_swapchain_properties_t`.
#[repr(C)]
#[derive(Default)]
struct Properties {
    descriptors: u32,
    memory: [u64; 3],
    most: u32,
}

const _: () = {
    assert!(size_of::<Init>() == 72);
    assert!(size_of::<Named>() == 40);
    assert!(size_of::<Constants>() == 152);
    assert!(size_of::<Properties>() == 40);
};

type Log = unsafe extern "C" fn(*const c_char, u32, *mut c_void);

struct Api {
    create: unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32,
    destroy: unsafe extern "C" fn(Handle) -> i32,
    log: unsafe extern "C" fn(Handle, u32, Log, *mut c_void) -> i32,
    latency: unsafe extern "C" fn(Handle, Handle) -> i32,
    init: unsafe extern "C" fn(Handle, HWND, *const DXGI_SWAP_CHAIN_DESC1, *const c_void, *mut c_void, *mut c_void, *const Init) -> i32,
    chain: unsafe extern "C" fn(Handle, *const GUID, *mut *mut c_void) -> i32,
    properties: unsafe extern "C" fn(Handle, *mut Properties) -> i32,
    count: unsafe extern "C" fn(Handle, u32) -> i32,
    on: unsafe extern "C" fn(Handle, u32) -> i32,
    name: unsafe extern "C" fn(Handle, *mut c_void, u32, *const Named) -> i32,
    constants: unsafe extern "C" fn(Handle, u32, *const Constants) -> i32,
    number: unsafe extern "C" fn(Handle, u32) -> i32,
    status: unsafe extern "C" fn(Handle, *mut Status) -> i32,
    xell_create: unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32,
    xell_destroy: unsafe extern "C" fn(Handle) -> i32,
    /// (The shortest a frame may be in microseconds, and whether it holds back.)
    xell_mode: unsafe extern "C" fn(Handle, *const [u32; 2]) -> i32,
    xell_sleep: unsafe extern "C" fn(Handle, u32) -> i32,
    xell_mark: unsafe extern "C" fn(Handle, u32, u32) -> i32,
    version: String,
}

/// The most it makes to each of the engine's frames on this card, as it says once it is there.
static MOST: AtomicU32 = AtomicU32::new(3);
/// How the engine's depth and motion are, as the frames said so far: a chain is made for one kind.
static KIND: AtomicU32 = AtomicU32::new(NEAR_IS_ONE);

/// Whether its files are there. (Nothing is loaded for that.)
pub(super) fn there() -> bool {
    folder_with(FOLDER, &FILES).is_ok()
}

/// How many it makes at the most, as far as is known, or why it makes none.
pub(super) fn ready() -> Result<u32, String> {
    api().map(|_| MOST.load(Relaxed))
}

// (Each field's type says what the function is.)
#[allow(clippy::missing_transmute_annotations)]
fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    let load = || {
        let folder = folder_with(FOLDER, &FILES)?;
        let [fg, xell] = FILES.map(|file| library(&folder.join(file)));
        let (fg, xell) = (fg?, xell?);
        // SAFETY: their functions, which are of these kinds (`xefg_swapchain.h`, `xefg_swapchain_d3d12.h`, `xell.h`, `xell_d3d12.h`).
        unsafe {
            let mut v = [0u16; 4];
            let version: unsafe extern "C" fn(*mut [u16; 4]) -> i32 = std::mem::transmute(function(fg, c"xefgSwapChainGetVersion")?);
            version(&mut v);
            Ok(Api {
                create: std::mem::transmute(function(fg, c"xefgSwapChainD3D12CreateContext")?),
                destroy: std::mem::transmute(function(fg, c"xefgSwapChainDestroy")?),
                log: std::mem::transmute(function(fg, c"xefgSwapChainSetLoggingCallback")?),
                latency: std::mem::transmute(function(fg, c"xefgSwapChainSetLatencyReduction")?),
                init: std::mem::transmute(function(fg, c"xefgSwapChainD3D12InitFromSwapChainDesc")?),
                chain: std::mem::transmute(function(fg, c"xefgSwapChainD3D12GetSwapChainPtr")?),
                properties: std::mem::transmute(function(fg, c"xefgSwapChainGetProperties")?),
                count: std::mem::transmute(function(fg, c"xefgSwapChainSetNumInterpolatedFrames")?),
                on: std::mem::transmute(function(fg, c"xefgSwapChainSetEnabled")?),
                name: std::mem::transmute(function(fg, c"xefgSwapChainD3D12TagFrameResource")?),
                constants: std::mem::transmute(function(fg, c"xefgSwapChainTagFrameConstants")?),
                number: std::mem::transmute(function(fg, c"xefgSwapChainSetPresentId")?),
                status: std::mem::transmute(function(fg, c"xefgSwapChainGetLastPresentStatus")?),
                xell_create: std::mem::transmute(function(xell, c"xellD3D12CreateContext")?),
                xell_destroy: std::mem::transmute(function(xell, c"xellDestroyContext")?),
                xell_mode: std::mem::transmute(function(xell, c"xellSetSleepMode")?),
                xell_sleep: std::mem::transmute(function(xell, c"xellSleep")?),
                xell_mark: std::mem::transmute(function(xell, c"xellAddMarkerData")?),
                version: format!("{}.{}.{}", v[0], v[1], v[2]),
            })
        }
    };
    API.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// What it has to say goes into the log.
unsafe extern "C" fn says(text: *const c_char, kind: u32, _: *mut c_void) {
    if !text.is_null() {
        // SAFETY: a text that ends, there for the call.
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        if kind >= 2 {
            tracing::warn!("frame generation: XeSS says: {}", text.trim_end());
        } else {
            tracing::debug!("frame generation: XeSS says: {}", text.trim_end());
        }
    }
}

fn done(what: &str, said: i32) -> Result<(), String> {
    if said >= 0 { Ok(()) } else { Err(format!("{what} ({said})")) }
}

/// Something of theirs that goes with this.
struct Own(Handle, unsafe extern "C" fn(Handle) -> i32);

impl Drop for Own {
    fn drop(&mut self) {
        // SAFETY: made for this one alone, and used by nobody any more.
        unsafe { (self.1)(self.0) };
    }
}

/// How the engine's depth and motion are, in its flags.
fn kind(said: &framegen::Said) -> u32 {
    let flag = |is: bool, flag| if is { flag } else { 0 };
    flag(said.depth_inverted, NEAR_IS_ONE) | flag(said.motion_size != said.render, MOTION_OF_OUTPUT) | flag(said.motion_jittered, MOTION_WITH_JITTER)
}

/// What the last present showed: how many pictures, if it made any.
fn made(on: bool, said: i32, status: &Status) -> Option<u32> {
    (on && said >= 0 && status.said >= 0 && status.shown > 1).then_some(status.shown)
}

/// Behind Intel's chain of buffers. It goes after the chain, and nothing of it may be with the card any more.
pub(super) struct Intel {
    api: &'static Api,
    // (In this order: the one needs the other.)
    fg: Own,
    xell: Own,
    /// The frame that is made now.
    number: u32,
    /// The last one that was held back.
    slept: Option<u32>,
    flags: u32,
    count: u32,
    /// It makes frames.
    on: bool,
    failed: u32,
}

// SAFETY: whoever has it has it alone.
unsafe impl Send for Intel {}

impl Intel {
    /// Its chain in the place of the one `factory` would make.
    pub(super) fn chain(
        factory: &IDXGIFactory2,
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        window: HWND,
        desc: &DXGI_SWAP_CHAIN_DESC1,
    ) -> Result<(IDXGISwapChain1, Intel), String> {
        let api = api()?;
        let own = |what: &str, make: unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32, destroy| {
            let mut at = std::ptr::null_mut();
            // SAFETY: a device that is there, and a place for the answer.
            done(what, unsafe { make(device.as_raw(), &mut at) })?;
            if at.is_null() { Err(format!("{what} gives nothing")) } else { Ok(Own(at, destroy)) }
        };
        let xell = own("XeLL", api.xell_create, api.xell_destroy)?;
        // SAFETY: made just now.
        done("XeLL does not hold back", unsafe { (api.xell_mode)(xell.0, &[0, 1]) })?;
        let fg = own("the generator", api.create, api.destroy)?;
        let flags = KIND.load(Relaxed);
        // (As many as it can: a number beyond that is refused, but not this one.)
        let d = Init { chain: std::ptr::null_mut(), flags, most: u32::MAX, nodes: [0; 2], heaps: [0; 4], pipelines: std::ptr::null_mut(), interface: FROM_BARE };
        let (mut at, mut properties) = (std::ptr::null_mut(), Properties::default());
        // SAFETY: both are there, and so is everything else for the calls.
        let chain = unsafe {
            (api.log)(fg.0, 2, says, std::ptr::null_mut());
            done("XeLL does not go with it", (api.latency)(fg.0, xell.0))?;
            done("the window gets no buffers of its", (api.init)(fg.0, window, desc, std::ptr::null(), queue.as_raw(), factory.as_raw(), &d))?;
            done("it does not give its buffers", (api.chain)(fg.0, &IDXGISwapChain4::IID, &mut at))?;
            if at.is_null() {
                return Err("it gives no buffers".into());
            }
            let chain = IDXGISwapChain4::from_raw(at);
            done("it does not say what it can", (api.properties)(fg.0, &mut properties))?;
            chain.cast::<IDXGISwapChain1>().map_err(crate::d3d::err("its buffers"))?
        };
        if properties.most == 0 {
            return Err("it makes none on this card".into());
        }
        MOST.store(properties.most, Relaxed);
        tracing::info!("frame generation: the window's buffers are XeSS {}'s, which makes up to {} to each of the engine's frames here", api.version, properties.most);
        Ok((chain, Intel { api, fg, xell, number: 0, slept: None, flags, count: 0, on: false, failed: 0 }))
    }

    /// Whether the frames are of another kind than its chain was made for: another one is wanted.
    pub(super) fn misfits(&self) -> bool {
        self.flags != KIND.load(Relaxed)
    }

    /// The frame `inputs` belong to is drawn in `list`: it gets to know all there is of it. `bare`: its picture without the interface, as large as the
    /// window's buffers, for pixels' programs to read. Without them there are no frames before it.
    ///
    /// # Safety
    /// `list` is open; the textures are as said, and stay until the card is through with this present.
    pub(super) unsafe fn frame(&mut self, list: &ID3D12GraphicsCommandList7, inputs: Option<&Inputs>, bare: Option<&ID3D12Resource>, size: [u32; 2]) {
        self.sleep();
        for mark in [SIMULATION[0], SIMULATION[1], SUBMISSION[0]] {
            self.mark(mark);
        }
        let named = match (inputs, bare) {
            // SAFETY: the caller's.
            (Some(inputs), Some(bare)) => unsafe { self.name(list, inputs, bare, size) },
            _ => Ok(false),
        };
        if let Err(why) = &named {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!("frame generation: XeSS does not take a frame: {why} (said once)");
            }
            self.fails(why);
        }
        self.turn(named == Ok(true));
    }

    /// # Safety
    /// As [`Self::frame`].
    unsafe fn name(&mut self, list: &ID3D12GraphicsCommandList7, inputs: &Inputs, bare: &ID3D12Resource, size: [u32; 2]) -> Result<bool, String> {
        let (said, copies) = (inputs.said(), inputs.copies());
        said.fits(copies)?;
        KIND.store(kind(said), Relaxed);
        if self.misfits() {
            return Ok(false);
        }
        let count = generator::of(Maker::Xess);
        if count == 0 {
            return Ok(false);
        }
        let (api, fg) = (self.api, self.fg.0);
        if count != self.count {
            // SAFETY: a number it said it can.
            done("so many frames", unsafe { (api.count)(fg, count) })?;
            self.count = count;
        }
        let [view, projection] = inputs.matrices();
        let constants = Constants {
            view,
            projection,
            jitter: said.jitter,
            motion_scale: said.motion_scale.map(|v| if v == 0.0 { 1.0 } else { v }),
            anew: (said.reset || !self.on).into(),
            milliseconds: 0.0,
        };
        let textures = [(DEPTH, copies.depth(), said.render, framegen::REST), (MOTION, copies.motion(), said.motion_size, framegen::REST), (BARE, bare, size, framegen::BARE_REST)];
        for (what, texture, size, state) in textures {
            let one = Named { what, until: ONLY_NOW, at: [0; 2], size, resource: texture.as_raw(), state: state.0 };
            // SAFETY: the caller's.
            done("a texture", unsafe { (api.name)(fg, list.as_raw(), self.number, &one) })?;
        }
        // SAFETY: as above.
        done("a camera", unsafe { (api.constants)(fg, self.number, &constants) })?;
        Ok(true)
    }

    fn turn(&mut self, on: bool) {
        if self.on != on {
            // SAFETY: it is there.
            let said = unsafe { (self.api.on)(self.fg.0, on.into()) };
            self.on = on && said >= 0;
        }
    }

    fn mark(&self, what: u32) {
        // SAFETY: it is there.
        unsafe { (self.api.xell_mark)(self.xell.0, self.number, what) };
    }

    /// Until the card can take the next frame; once for each.
    fn sleep(&mut self) {
        if self.slept.replace(self.number) != Some(self.number) {
            // SAFETY: it is there.
            unsafe { (self.api.xell_sleep)(self.xell.0, self.number) };
        }
    }

    /// Right before the present.
    pub(super) fn presents(&mut self) {
        self.mark(SUBMISSION[1]);
        // SAFETY: it is there.
        unsafe { (self.api.number)(self.fg.0, self.number) };
        self.mark(PRESENT[0]);
    }

    /// Right after it: how many pictures the window shows for it.
    pub(super) fn presented(&mut self) -> u32 {
        self.mark(PRESENT[1]);
        let mut status = Status::default();
        // SAFETY: it is there, with a place for the answer.
        let said = unsafe { (self.api.status)(self.fg.0, &mut status) };
        self.number = self.number.wrapping_add(1);
        if self.on && status.said < 0 {
            self.fails(&format!("it made none ({})", status.said));
            self.turn(false);
        }
        let shown = made(self.on, said, &status);
        if shown.is_some() {
            self.failed = 0;
        }
        // (The next one begins here.)
        self.sleep();
        shown.unwrap_or(1)
    }

    fn fails(&mut self, why: &str) {
        self.failed += 1;
        if self.failed == TOO_MANY {
            generator::gave_up(Maker::Xess, why.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_present_that_made_some_showed_more_than_one() {
        let status = |shown, said| Status { shown, said, on: 1 };
        assert_eq!([made(true, 0, &status(2, 0)), made(true, 0, &status(4, 0))], [Some(2), Some(4)]);
        assert_eq!([made(true, 0, &status(1, 0)), made(false, 0, &status(2, 0)), made(true, -1, &status(2, 0)), made(true, 0, &status(2, -1))], [None; 4]);
    }

    #[test]
    fn a_chain_is_for_one_kind_of_depth_and_motion() {
        let said = framegen::Said {
            render: [1280, 720],
            motion_size: [1280, 720],
            motion_scale: [1.0; 2],
            jitter: [0.0; 2],
            reset: false,
            planes: [1000.0, 0.1],
            fov: 1.0,
            depth_inverted: true,
            motion_jittered: false,
        };
        assert_eq!(kind(&said), NEAR_IS_ONE);
        assert_eq!(kind(&framegen::Said { motion_size: [1920, 1080], motion_jittered: true, depth_inverted: false, ..said }), MOTION_OF_OUTPUT | MOTION_WITH_JITTER);
    }

    #[test]
    fn what_goes_with_it_goes_in_order() {
        static WENT: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
        unsafe extern "C" fn goes(at: Handle) -> i32 {
            WENT.lock().unwrap().push(at as usize);
            0
        }
        struct Both {
            _fg: Own,
            _xell: Own,
        }
        drop(Both { _xell: Own(2 as Handle, goes), _fg: Own(1 as Handle, goes) });
        assert_eq!(*WENT.lock().unwrap(), [1, 2]);
    }
}
