//! Intel's XeSS on what the engine hands over: `libxess.dll`, out of the folder that whoever starts the program names (`VIbe_PC_XESS_PATH`). It runs on
//! any card with programs of shader model 6.4, on Intel's with their own units.
//!
//! What it wants to know (`xess.h`, `xess_d3d12.h`) is what the engine says, in nearly the same terms: the jitter in pixels, the motion from this
//! picture to the last one in pixels with a factor, and the inverse of what the colours were multiplied with. It has a setting for each range of sizes
//! ([`setting`]), and takes smaller pictures within one. What it makes for one size stays as DLSS's does ([`super::dlss`]).
//!
//! Taken from another port under the GPL-3.0-or-later.
use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12GraphicsCommandList7};
use windows::core::Interface;

use super::described::{BRIGHT, FINDS_EXPOSURE, MOTION_OF_OUTPUT, MOTION_WITH_JITTER, NEAR_IS_ONE, Picture, Wanted};
use super::dlss::Memory;
use super::ffx::{folder_with, function, library};
use super::{Pictures, tell_size};
use crate::render::textures::Tex;

/// Who starts the program names the folder with this.
pub(crate) const FOLDER: &str = "VIbe_PC_XESS_PATH";
const LIBRARY: &str = "libxess.dll";

type Handle = *mut c_void;

/// `xess_d3d12_init_params_t`.
#[repr(C)]
struct Init {
    output: [u32; 2],
    setting: i32,
    flags: u32,
    nodes: [u32; 2],
    /// Heaps of ours for its own buffers and textures, and a library of pipelines: none.
    heaps: [u64; 4],
    pipelines: *mut c_void,
}

/// `xess_d3d12_execute_params_t`.
#[repr(C)]
struct Execute {
    colour: *mut c_void,
    motion: *mut c_void,
    depth: *mut c_void,
    exposure: *mut c_void,
    follows: *mut c_void,
    output: *mut c_void,
    jitter: [f32; 2],
    exposure_scale: f32,
    anew: u32,
    drawn: [u32; 2],
    /// Where in each of them the picture begins.
    at: [[u32; 2]; 6],
    descriptors: *mut c_void,
    first: u32,
}

const _: () = {
    assert!(size_of::<Init>() == 64);
    assert!(std::mem::offset_of!(Execute, jitter) == 48);
    assert!(std::mem::offset_of!(Execute, drawn) == 64);
    assert!(std::mem::offset_of!(Execute, descriptors) == 120);
    assert!(size_of::<Execute>() == 136);
};

/// `xess_init_flags_t`.
const HIGH_RES_MOTION: u32 = 1;
const INVERTED_DEPTH: u32 = 1 << 1;
const EXPOSURE_TEXTURE: u32 = 1 << 2;
const DARK: u32 = 1 << 6;
const JITTERED_MOTION: u32 = 1 << 7;
const FINDS: u32 = 1 << 8;

struct Api {
    create: unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32,
    build: unsafe extern "C" fn(Handle, *mut c_void, bool, u32) -> i32,
    init: unsafe extern "C" fn(Handle, *const Init) -> i32,
    execute: unsafe extern "C" fn(Handle, *mut c_void, *const Execute) -> i32,
    destroy: unsafe extern "C" fn(Handle) -> i32,
    motion_scale: unsafe extern "C" fn(Handle, f32, f32) -> i32,
    exposure: unsafe extern "C" fn(Handle, f32) -> i32,
    log: unsafe extern "C" fn(Handle, i32, Option<unsafe extern "C" fn(*const c_char, i32)>) -> i32,
    version: String,
}

/// Whether its file is there. (Nothing is loaded for that.)
pub(crate) fn there() -> bool {
    folder_with(FOLDER, &[LIBRARY]).is_ok()
}

fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    let folder = folder_with(FOLDER, &[LIBRARY])?;
    let load = || {
        let at = library(&folder.join(LIBRARY))?;
        // SAFETY: its functions, which are of these kinds; the first writes four numbers of 16 bits.
        unsafe {
            let mut v = [0u16; 4];
            let version: unsafe extern "C" fn(*mut [u16; 4]) -> i32 = std::mem::transmute::<usize, _>(function(at, c"xessGetVersion")?);
            version(&mut v);
            Ok(Api {
                create: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32>(function(at, c"xessD3D12CreateContext")?),
                build: std::mem::transmute::<usize, unsafe extern "C" fn(Handle, *mut c_void, bool, u32) -> i32>(function(at, c"xessD3D12BuildPipelines")?),
                init: std::mem::transmute::<usize, unsafe extern "C" fn(Handle, *const Init) -> i32>(function(at, c"xessD3D12Init")?),
                execute: std::mem::transmute::<usize, unsafe extern "C" fn(Handle, *mut c_void, *const Execute) -> i32>(function(at, c"xessD3D12Execute")?),
                destroy: std::mem::transmute::<usize, unsafe extern "C" fn(Handle) -> i32>(function(at, c"xessDestroyContext")?),
                motion_scale: std::mem::transmute::<usize, unsafe extern "C" fn(Handle, f32, f32) -> i32>(function(at, c"xessSetVelocityScale")?),
                exposure: std::mem::transmute::<usize, unsafe extern "C" fn(Handle, f32) -> i32>(function(at, c"xessSetExposureMultiplier")?),
                log: std::mem::transmute::<usize, unsafe extern "C" fn(Handle, i32, Option<unsafe extern "C" fn(*const c_char, i32)>) -> i32>(function(at, c"xessSetLoggingCallback")?),
                version: format!("{}.{}.{}", v[0], v[1], v[2]),
            })
        }
    };
    API.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// What it answers. (Above nought it is done, with something to say.)
fn done(what: &str, said: i32) -> Result<(), String> {
    let why = match said {
        0.. => return Ok(()),
        -1 => "it does not know this card",
        -2 => "the card's driver is too old for it",
        -4 => "it makes no sense",
        -5 => "there is no memory for it",
        -6 => "the device went",
        -10 => "it does not do that",
        -11 => "a library is missing",
        _ => "it does not say why",
    };
    Err(format!("{what}: {why} ({said})"))
}

/// What it has to say goes into the log.
unsafe extern "C" fn says(text: *const c_char, kind: i32) {
    if !text.is_null() {
        // SAFETY: a text that ends, there for the call.
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        tracing::warn!("the upscaler: XeSS says ({}): {}", if kind >= 3 { "an error" } else { "a warning" }, text.trim_end());
    }
}

/// `xess_quality_settings_t` for so many times the drawn picture's size: the one whose range has it.
fn setting(drawn: [u32; 2], output: [u32; 2]) -> i32 {
    let times = |n: usize| output[n] as f32 / drawn[n].max(1) as f32;
    match times(0).max(times(1)) {
        t if t <= 1.01 => 106,
        t if t <= 1.51 => 104,
        t if t <= 1.71 => 103,
        t if t <= 2.01 => 102,
        t if t <= 2.31 => 101,
        _ => 100,
    }
}

/// Its flags, of what the engine says of its pictures. `exposure`: the engine hands one over.
fn flags(how: u32, exposure: bool) -> u32 {
    let is = |what: u32| how & what != 0;
    let given = exposure && !is(FINDS_EXPOSURE);
    [(!is(BRIGHT), DARK), (is(MOTION_OF_OUTPUT), HIGH_RES_MOTION), (is(MOTION_WITH_JITTER), JITTERED_MOTION), (is(NEAR_IS_ONE), INVERTED_DEPTH), (given, EXPOSURE_TEXTURE), (!given, FINDS)]
        .into_iter()
        .map(|(yes, flag)| if yes { flag } else { 0 })
        .sum()
}

/// What one is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct For {
    flags: u32,
    setting: i32,
    /// The largest picture it gets.
    drawn: [u32; 2],
    output: [u32; 2],
}

impl For {
    fn of(wanted: &Wanted, picture: &Picture, exposure: bool) -> For {
        let drawn = [0, 1].map(|n| wanted.drawn[n].max(picture.drawn[n]).min(picture.upscaled[n]));
        For { flags: flags(wanted.how, exposure), setting: setting(drawn, picture.upscaled), drawn, output: picture.upscaled }
    }
}

struct Made {
    context: Handle,
    of: For,
    memory: Memory,
    /// What it was told last.
    motion_scale: [f32; 2],
    exposure: f32,
    /// When it was used last.
    used: Instant,
}

pub(super) struct Xess {
    api: &'static Api,
    device: ID3D12Device,
    /// The one that is used is the last.
    made: Vec<Made>,
    /// What could not be made: not tried again with every picture.
    refused: Option<For>,
}

// SAFETY: a context may be used on any thread, by one at a time; whoever has this has it alone.
unsafe impl Send for Xess {}

impl Xess {
    pub(super) fn begin(device: &ID3D12Device) -> Result<Xess, String> {
        let api = api()?;
        let xess = Xess { api, device: device.clone(), made: Vec::new(), refused: None };
        // (It says here whether it takes the card.)
        let context = xess.context()?;
        // SAFETY: just made, and used by nobody.
        unsafe { (api.destroy)(context) };
        Ok(xess)
    }

    pub(super) fn line(&self) -> String {
        format!("XeSS {} is there", self.api.version)
    }

    fn context(&self) -> Result<Handle, String> {
        let mut context = std::ptr::null_mut();
        // SAFETY: a device that is there, and a place for the answer.
        done("XeSS cannot be begun", unsafe { (self.api.create)(self.device.as_raw(), &mut context) })?;
        if context.is_null() { Err("XeSS cannot be begun".into()) } else { Ok(context) }
    }

    /// Makes the picture large in `list`. `number`: the engine's upscaler, and the how manieth picture of it. `Ok(true)`: with what was before in mind.
    ///
    /// # Safety
    /// `list` is open; shaders may read the pictures at this place of it, and write the output; they stay until the card has run it.
    pub(super) unsafe fn run(&mut self, list: &ID3D12GraphicsCommandList7, wanted: &Wanted, picture: &Picture, of: &Pictures, number: (u64, u64)) -> Result<bool, String> {
        let what = For::of(wanted, picture, of.exposure.is_some());
        match self.made.iter().position(|m| m.of == what) {
            Some(n) => {
                let last = self.made.len() - 1;
                self.made.swap(n, last);
            }
            None if self.refused == Some(what) => return Err("XeSS cannot be made for these sizes".into()),
            None => {
                let made = self.make(what);
                self.refused = made.is_err().then_some(what);
                self.made.push(made?);
            }
        }
        let (api, made) = (self.api, self.made.last_mut().ok_or("just made")?);
        let anew = picture.anew || made.memory.is_of_another(number);
        // (Whatever goes wrong from here on: the next one has nothing before it.)
        made.memory.got(number, false);
        let p = picture.sound();
        // SAFETY: a context that is ready.
        unsafe {
            if made.motion_scale != p.motion_scale {
                done("XeSS and the motion's scale", (api.motion_scale)(made.context, p.motion_scale[0], p.motion_scale[1]))?;
                made.motion_scale = p.motion_scale;
            }
            if made.exposure != p.exposed {
                done("XeSS and the exposure", (api.exposure)(made.context, 1.0 / p.exposed))?;
                made.exposure = p.exposed;
            }
        }
        let raw = |t: &Tex| t.resource.as_raw();
        let d = Execute {
            colour: raw(of.colour),
            motion: raw(of.motion),
            depth: raw(of.depth),
            exposure: of.exposure.filter(|_| what.flags & EXPOSURE_TEXTURE != 0).map_or(std::ptr::null_mut(), raw),
            follows: std::ptr::null_mut(),
            output: raw(of.output),
            jitter: p.jitter,
            exposure_scale: 1.0,
            anew: anew.into(),
            drawn: p.drawn,
            at: [[0; 2]; 6],
            descriptors: std::ptr::null_mut(),
            first: 0,
        };
        // SAFETY: by contract, and as above.
        let said = unsafe { (api.execute)(made.context, list.as_raw(), &d) };
        // (After it was written into the list: that one was begun before.)
        made.used = Instant::now();
        done("XeSS refused a picture", said)?;
        made.memory.got(number, true);
        Ok(!anew)
    }

    fn make(&self, of: For) -> Result<Made, String> {
        let (api, context, began) = (self.api, self.context()?, Instant::now());
        let d = Init { output: of.output, setting: of.setting, flags: of.flags, nodes: [1; 2], heaps: [0; 4], pipelines: std::ptr::null_mut() };
        // SAFETY: a context that was just made, and descriptions that are there for the calls. (Its pipelines are made here and not with a picture.)
        let ready = unsafe {
            (api.log)(context, 2, Some(says));
            done("XeSS and its pipelines", (api.build)(context, std::ptr::null_mut(), true, of.flags)).and_then(|()| done("XeSS", (api.init)(context, &d)))
        };
        let size = tell_size(of.drawn, of.output);
        if let Err(why) = ready {
            // SAFETY: as above; nobody used it.
            unsafe { (api.destroy)(context) };
            return Err(format!("{size}: {why}"));
        }
        tracing::info!("the upscaler: XeSS {} made in {} ms: {size} (setting {}, flags {:#x})", api.version, began.elapsed().as_millis(), of.setting, of.flags);
        Ok(Made { context, of, memory: Memory::default(), motion_scale: [0.0; 2], exposure: 0.0, used: Instant::now() })
    }

    /// Lets go of what is not used any more; `none`: nothing is. `through`: whether the card is through with every list begun before a moment.
    pub(super) fn tidy(&mut self, none: bool, through: impl Fn(Instant) -> bool) {
        for n in (0..self.made.len()).rev() {
            if (none || n + 1 < self.made.len()) && through(self.made[n].used) {
                // (Not `swap_remove`: the last one is the one that is used.)
                let made = self.made.remove(n);
                // SAFETY: the card is through with the lists it was in, and it is in no other: it is gone from here.
                unsafe { (self.api.destroy)(made.context) };
                tracing::debug!("the upscaler: XeSS for {} given back", tell_size(made.of.drawn, made.of.output));
            }
        }
        if none {
            self.refused = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_the_setting_whose_range_has_it() {
        // (As the engine draws them for 3840x2160: `engine::upscaler::drawn`.)
        let modes = [[3840, 2160], [2960, 1664], [2560, 1440], [2224, 1248], [1920, 1088], [1280, 720]];
        assert_eq!(modes.map(|drawn| setting(drawn, [3840, 2160])), [106, 104, 104, 102, 102, 100]);
    }

    #[test]
    fn it_is_told_what_the_engine_says_of_its_pictures() {
        assert_eq!(flags(BRIGHT | NEAR_IS_ONE | FINDS_EXPOSURE, true), INVERTED_DEPTH | FINDS);
        assert_eq!(flags(BRIGHT | NEAR_IS_ONE, true), INVERTED_DEPTH | EXPOSURE_TEXTURE);
        assert_eq!(flags(MOTION_OF_OUTPUT | MOTION_WITH_JITTER, false), DARK | HIGH_RES_MOTION | JITTERED_MOTION | FINDS);
    }

    #[test]
    fn an_answer_above_nothing_is_none_to_worry_about() {
        assert_eq!([0, 1, 2].map(|said| done("x", said)), [Ok(()), Ok(()), Ok(())]);
        assert!(done("x", -2).unwrap_err().contains("driver"));
    }
}
