//! AMD's FSR frame generation, through FidelityFX ([`crate::upscaler::ffx`]): one picture between two of the engine's, on any card.
//!
//! It is one of those who make pictures between the engine's ([`super::between`]), so AMD's own chain of window buffers is not used: the pictures wait
//! and are shown in their turn as any others are, and the interface is laid over them afterwards. A frame is given to it by three calls in the
//! present's list, under one number: how it is to work, the frame's depth, motion and camera, and the picture itself. A number that does not follow
//! the last one, or a word of ours, has it begin anew; such a frame is given to it, for the next one, and shown alone.
//!
//! Taken from another port under the GPL-3.0-or-later.
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::between::{Between, Newest};
use super::framegen::{self, Copies, turn};
use super::generator::{self, Maker};
use crate::upscaler::ffx::{self, Api, Backend, DONE, Header, Resource};

const CREATE: u64 = 0x2_0001;
const CONFIGURE: u64 = 0x2_0002;
const GENERATE: u64 = 0x2_0003;
const PREPARE: u64 = 0x2_000C;
const HEADERS: u64 = 0x2_000E;
/// Of which version's headers the descriptions are: 4.0.2.
const VERSION: u32 = 4 << 22 | 2;

/// `FfxApiCreateContextFramegenerationFlags`.
const MOTION_OF_OUTPUT: u32 = 1 << 1;
const MOTION_WITH_JITTER: u32 = 1 << 2;
const NEAR_IS_ONE: u32 = 1 << 3;
const BRIGHT: u32 = 1 << 5;
/// `FFX_FRAMEGENERATION_FLAG_NO_SWAPCHAIN_CONTEXT_NOTIFY`: there is no chain of its own.
const NO_CHAIN: u32 = 1 << 3;

/// So many frames one after the other that it did not make: it is not asked any more.
const TOO_MANY: u32 = 30;
/// What a list used stays for so many more: no more of them are ever with the card.
const KEPT: usize = 9;

/// `ffxCreateContextDescFrameGeneration`.
#[repr(C)]
struct Create {
    header: Header,
    flags: u32,
    shown: [u32; 2],
    drawn: [u32; 2],
    format: u32,
}

/// `ffxCreateContextDescFrameGenerationVersion`.
#[repr(C)]
struct Headers {
    header: Header,
    version: u32,
}

/// `ffxConfigureDescFrameGeneration`.
#[repr(C)]
struct Configure {
    header: Header,
    chain: *mut c_void,
    /// Functions of ours it would call, and what with: none.
    calls: [*const c_void; 4],
    on: bool,
    beside: bool,
    bare: Resource,
    flags: u32,
    only_generated: bool,
    rect: [i32; 4],
    number: u64,
}

/// `ffxDispatchDescFrameGenerationPrepareV2`.
#[repr(C)]
struct Prepare {
    header: Header,
    number: u64,
    flags: u32,
    list: *mut c_void,
    drawn: [u32; 2],
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    milliseconds: f32,
    anew: bool,
    planes: [f32; 2],
    angle: f32,
    metres: f32,
    depth: Resource,
    motion: Resource,
    position: [f32; 3],
    up: [f32; 3],
    right: [f32; 3],
    forward: [f32; 3],
}

/// `ffxDispatchDescFrameGeneration`.
#[repr(C)]
struct Generate {
    header: Header,
    list: *mut c_void,
    picture: Resource,
    into: [Resource; 4],
    count: u32,
    anew: bool,
    curve: u32,
    nits: [f32; 2],
    rect: [i32; 4],
    number: u64,
}

const _: () = {
    assert!(size_of::<Create>() == 40);
    assert!(size_of::<Configure>() == 144);
    assert!(size_of::<Prepare>() == 232);
    assert!(size_of::<Generate>() == 312);
};

/// Whether its files are there. (Nothing is loaded for that.)
pub(super) fn there() -> bool {
    ffx::there(ffx::GENERATES)
}

/// Whether it can do it on this card, or why not. The first who asks waits until it is loaded.
pub(super) fn ready() -> Result<(), String> {
    static READY: OnceLock<Result<(), String>> = OnceLock::new();
    let device = &super::card::get().ok_or("there is no card yet")?.device;
    let find = || {
        let versions = ffx::versions(ffx::api(ffx::GENERATES)?, device, CREATE);
        if versions.is_empty() {
            return Err("FidelityFX has none for this card".to_owned());
        }
        tracing::info!("frame generation: FSR is there (it has {})", versions.join(", "));
        Ok(())
    };
    READY.get_or_init(find).clone()
}

/// How a picture's numbers become light (`FfxApiBackbufferTransferFunction`), and the light of the least and the most of them (nits).
fn curve(format: DXGI_FORMAT, bright: bool) -> (u32, [f32; 2]) {
    match format {
        DXGI_FORMAT_R16G16B16A16_FLOAT => (2, [0.0, 80.0]),
        _ if bright => (1, [0.0, 10_000.0]),
        _ => (0, [0.0; 2]),
    }
}

/// What one is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct For {
    flags: u32,
    shown: [u32; 2],
    /// The largest it was drawn at.
    drawn: [u32; 2],
    format: DXGI_FORMAT,
}

impl For {
    /// An error says what of it makes no sense: it is not always told so by an answer.
    fn sound(self) -> Result<For, String> {
        let ([w, h], [dw, dh]) = (self.shown, self.drawn);
        if [w, h, dw, dh].contains(&0) || dw > w || dh > h {
            return Err(format!("pictures of {w}x{h} drawn at {dw}x{dh} are nothing for it"));
        }
        if ffx::surface(self.format) == 0 { Err(format!("it knows no pictures of format {}", self.format.0)) } else { Ok(self) }
    }

    /// Whether one that was made for this does for `other` too.
    fn does_for(&self, other: &For) -> bool {
        (self.flags, self.shown, self.format) == (other.flags, other.shown, other.format) && self.drawn[0] >= other.drawn[0] && self.drawn[1] >= other.drawn[1]
    }
}

struct Made {
    api: &'static Api,
    context: ffx::Context,
    of: For,
    /// The next frame's.
    number: u64,
}

// SAFETY: whoever has it has it alone.
unsafe impl Send for Made {}

impl Drop for Made {
    fn drop(&mut self) {
        // SAFETY: a context of its own. Whoever lets go of this knows that the card is through with it.
        unsafe { (self.api.destroy)(&mut self.context, std::ptr::null()) };
    }
}

impl Made {
    fn new(device: &ID3D12Device, of: For) -> Result<Made, String> {
        let api = ffx::api(ffx::GENERATES)?;
        let of = of.sound()?;
        let began = Instant::now();
        let mut backend = Backend::of(device);
        let mut headers = Headers { header: Header { of: HEADERS, next: &mut backend.header }, version: VERSION };
        let mut d = Create { header: Header { of: CREATE, next: &mut headers.header }, flags: of.flags, shown: of.shown, drawn: of.drawn, format: ffx::surface(of.format) };
        let mut context = std::ptr::null_mut();
        // SAFETY: descriptions that are there for the call.
        let said = unsafe { (api.create)(&mut context, &mut d.header, std::ptr::null()) };
        if said != DONE || context.is_null() {
            return Err(format!("it cannot be made for {of:?} ({said})"));
        }
        let version = ffx::version(api, &mut context);
        tracing::info!("frame generation: FSR {version} made in {} ms: {of:?}", began.elapsed().as_millis());
        Ok(Made { api, context, of, number: 0 })
    }

    /// Records what makes the picture before `f`'s.
    ///
    /// # Safety
    /// `list` is open; the textures are as [`Frame`] says, and all of it stays until the card has run it.
    unsafe fn record(&mut self, list: &ID3D12GraphicsCommandList7, f: &Frame) -> Result<(), String> {
        let number = self.number;
        self.number += 1;
        let rect = [0, 0, self.of.shown[0] as i32, self.of.shown[1] as i32];
        let told = |what: &str, said: u32| if said == DONE { Ok(()) } else { Err(format!("it refused {what} ({said})")) };
        let none = std::ptr::null_mut();
        let how = Configure {
            header: Header::new(CONFIGURE),
            chain: none,
            calls: [std::ptr::null(); 4],
            on: true,
            beside: false,
            bare: Resource::NONE,
            flags: NO_CHAIN,
            only_generated: false,
            rect,
            number,
        };
        let said = f.said;
        let own = DXGI_FORMAT_UNKNOWN;
        let [right, up, forward, position] = f.camera;
        let frame = Prepare {
            header: Header::new(PREPARE),
            number,
            flags: NO_CHAIN,
            list: list.as_raw(),
            drawn: said.render,
            jitter: said.jitter,
            motion_scale: said.motion_scale.map(|v| if v == 0.0 { 1.0 } else { v }),
            milliseconds: f.milliseconds,
            anew: f.anew,
            planes: said.planes,
            angle: said.fov,
            metres: 0.0,
            depth: Resource::of(f.copies.depth(), own, ffx::READ),
            motion: Resource::of(f.copies.motion(), own, ffx::READ),
            position,
            up,
            right,
            forward,
        };
        let (curve, nits) = curve(self.of.format, f.bright);
        let mut into = [Resource::NONE; 4];
        into[0] = Resource::of(f.into, self.of.format, ffx::WRITTEN);
        let picture = Generate {
            header: Header::new(GENERATE),
            list: list.as_raw(),
            picture: Resource::of(f.picture, self.of.format, ffx::READ),
            into,
            count: 1,
            anew: f.anew,
            curve,
            nits,
            rect,
            number,
        };
        // SAFETY: by contract; descriptions that are there for the calls.
        unsafe {
            told("how it is to work", (self.api.configure)(&mut self.context, &how.header))?;
            told("a frame", (self.api.dispatch)(&mut self.context, &frame.header))?;
            told("a picture", (self.api.dispatch)(&mut self.context, &picture.header))
        }
    }
}

/// What it gets of a frame.
struct Frame<'a> {
    copies: &'a Copies,
    said: &'a framegen::Said,
    /// To the right, up, ahead, and where it is.
    camera: [[f32; 3]; 4],
    /// Read outside of pixels' programs, and written by any.
    picture: &'a ID3D12Resource,
    into: &'a ID3D12Resource,
    bright: bool,
    milliseconds: f32,
    anew: bool,
}

/// How long the engine's frames take, and whether one took so long that what was before it is of no use.
#[derive(Default)]
struct Pace {
    last: Option<Instant>,
    usual: Option<Duration>,
}

impl Pace {
    /// The milliseconds since the frame before, and whether there was a gap.
    fn next(&mut self, now: Instant) -> (f32, bool) {
        let Some(took) = self.last.replace(now).map(|last| now.saturating_duration_since(last)) else { return (16.7, true) };
        let gap = took > Duration::from_millis(100) || self.usual.is_some_and(|usual| took > (usual * 3).max(Duration::from_millis(30)));
        self.usual = Some(self.usual.map_or(took, |usual| (usual * 7 + took) / 8));
        ((took.as_secs_f32() * 1000.0).clamp(1.0, 100.0), gap)
    }
}

#[derive(Default)]
pub(super) struct Fsr {
    made: Option<Made>,
    /// What the last lists used, the newest last.
    kept: VecDeque<(Option<Arc<Copies>>, Option<Made>)>,
    /// It got the frame before this one.
    goes_on: bool,
    pace: Pace,
    failed: u32,
}

impl Between for Fsr {
    fn each(&mut self) -> usize {
        generator::of(Maker::Fsr) as usize
    }

    unsafe fn make(&mut self, list: &ID3D12GraphicsCommandList7, newest: &Newest, into: &[ID3D12Resource]) -> Result<bool, String> {
        while self.kept.len() >= KEPT {
            self.kept.pop_front();
        }
        self.kept.push_back((None, None));
        let (milliseconds, gap) = self.pace.next(Instant::now());
        // (A menu, a loading screen: nobody made that picture large, or not with one of ours.)
        let Some(inputs) = newest.inputs else {
            self.goes_on = false;
            return Ok(false);
        };
        // SAFETY: the caller's.
        let made = unsafe { self.record(list, newest, inputs, into, milliseconds, gap) };
        self.goes_on = made.is_ok();
        self.failed = if made.is_ok() { 0 } else { self.failed + 1 };
        if let Err(why) = &made
            && self.failed == TOO_MANY
        {
            generator::gave_up(Maker::Fsr, why.clone());
        }
        made
    }

    fn ends(&mut self) {
        *self = Fsr::default();
    }
}

impl Fsr {
    /// # Safety
    /// As [`Between::make`].
    unsafe fn record(
        &mut self,
        list: &ID3D12GraphicsCommandList7,
        newest: &Newest,
        inputs: &framegen::Inputs,
        into: &[ID3D12Resource],
        milliseconds: f32,
        gap: bool,
    ) -> Result<bool, String> {
        let device = &super::card::get().ok_or("there is no card")?.device;
        if ffx::gone(device) {
            return Err("the device is gone".into());
        }
        let (said, copies) = (inputs.said(), inputs.copies());
        said.fits(copies)?;
        let into = into.first().ok_or("there is no room for a picture")?;
        let (_, nits) = curve(newest.format, newest.bright);
        let flags = [
            (said.motion_size != said.render, MOTION_OF_OUTPUT),
            (said.motion_jittered, MOTION_WITH_JITTER),
            (said.depth_inverted, NEAR_IS_ONE),
            (nits[1] > 0.0, BRIGHT),
        ];
        let flags = flags.into_iter().map(|(is, flag)| if is { flag } else { 0 }).sum();
        let of = For { flags, shown: newest.size, drawn: said.render, format: newest.format };
        let mut anew = gap || said.reset || !newest.follows || !self.goes_on;
        if self.made.as_ref().is_none_or(|made| !made.of.does_for(&of)) {
            let before = self.made.take();
            if let Some(last) = self.kept.back_mut() {
                last.1 = before;
            }
            self.made = Some(Made::new(device, of)?);
            anew = true;
        }
        if let Some(last) = self.kept.back_mut() {
            last.0 = Some(copies.clone());
        }
        let made = self.made.as_mut().ok_or("just made")?;
        let frame = Frame { copies, said, camera: inputs.axes(), picture: newest.picture, into, bright: newest.bright, milliseconds, anew };
        // SAFETY: the caller's: both are at home, and are so again afterwards.
        let done = unsafe {
            turn(list, newest.picture, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            turn(list, into, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            let done = made.record(list, &frame);
            turn(list, into, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON);
            turn(list, newest.picture, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COMMON);
            done
        };
        done.map(|()| !anew)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OF: For = For { flags: NEAR_IS_ONE, shown: [2560, 1440], drawn: [1712, 960], format: DXGI_FORMAT_R8G8B8A8_UNORM };

    #[test]
    fn one_is_made_only_for_what_makes_sense() {
        assert_eq!(OF.sound(), Ok(OF));
        for bad in [For { shown: [0, 1440], ..OF }, For { drawn: [1712, 0], ..OF }, For { drawn: [2561, 960], ..OF }, For { format: DXGI_FORMAT_BC1_UNORM, ..OF }] {
            assert!(bad.sound().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_smaller_picture_needs_no_other() {
        assert!(OF.does_for(&OF) && OF.does_for(&For { drawn: [1280, 720], ..OF }));
        assert!(!OF.does_for(&For { drawn: [2560, 1440], ..OF }) && !OF.does_for(&For { shown: [3840, 2160], ..OF }));
        assert!(!OF.does_for(&For { flags: 0, ..OF }) && !OF.does_for(&For { format: DXGI_FORMAT_R16G16B16A16_FLOAT, ..OF }));
    }

    #[test]
    fn pictures_for_a_bright_screen_are_told_apart() {
        let of = |format, bright| curve(format, bright).0;
        assert_eq!([of(DXGI_FORMAT_R8G8B8A8_UNORM, false), of(DXGI_FORMAT_R10G10B10A2_UNORM, false), of(DXGI_FORMAT_R10G10B10A2_UNORM, true)], [0, 0, 1]);
        assert_eq!(of(DXGI_FORMAT_R16G16B16A16_FLOAT, false), 2);
    }

    #[test]
    fn a_gap_is_a_frame_far_longer_than_the_others() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        let mut at = |ms: u64| pace.next(start + Duration::from_millis(ms));
        assert!(at(0).1, "nothing was before the first");
        assert_eq!((1..20).map(|n| at(16 * n)).filter(|(ms, gap)| !gap && (*ms - 16.0).abs() < 0.01).count(), 19);
        assert!(!at(16 * 19 + 40).1 && at(16 * 19 + 40 + 90).1 && at(1000).1);
    }
}
