//! AMD's FSR on what the engine hands over, through FidelityFX ([`super::ffx`]). The engine's descriptions are of the interface that this takes too, so
//! it hears what the engine says, with our list and our textures in it.
//!
//! What it makes for one size of the drawn picture and of the output stays until another is wanted, as DLSS's ([`super::dlss`]): the engine makes its
//! upscaler anew far more often than those change.
//!
//! Taken from another port under the GPL-3.0-or-later.
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12GraphicsCommandList7};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::Interface;

use super::described::{PICTURE, Picture, UPSCALER, Wanted};
use super::dlss::Memory;
use super::ffx::{self, Api, Backend, Header, Resource};
use super::{Pictures, tell_size};
use crate::render::textures::Tex;

/// `ffxCreateContextDescUpscale`.
#[repr(C)]
struct Create {
    header: Header,
    how: u32,
    drawn: [u32; 2],
    output: [u32; 2],
    says: Option<unsafe extern "C" fn(u32, *const u16)>,
}

/// `ffxCreateContextDescUpscaleVersion`: of which version's headers the descriptions are.
#[repr(C)]
struct Headers {
    header: Header,
    version: u32,
}
const HEADERS: u64 = 0x1_000B;

/// `ffxDispatchDescUpscale`.
#[repr(C)]
struct Dispatch {
    header: Header,
    list: *mut c_void,
    /// The colours, depth, motion, exposure, what is to follow at once, what is seen through, and the output.
    resources: [Resource; 7],
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    drawn: [u32; 2],
    upscaled: [u32; 2],
    sharpens: u8,
    sharpness: f32,
    milliseconds: f32,
    exposed: f32,
    anew: u8,
    planes: [f32; 2],
    angle: f32,
    metres: f32,
    wishes: u32,
}

const _: () = {
    assert!(size_of::<Create>() == 0x30);
    assert!(std::mem::offset_of!(Dispatch, jitter) == 0x168);
    assert!(std::mem::offset_of!(Dispatch, sharpness) == 0x18C);
    assert!(std::mem::offset_of!(Dispatch, anew) == 0x198);
    assert!(size_of::<Dispatch>() == 0x1B0);
};

/// The first things it has to say go into the log.
unsafe extern "C" fn says(kind: u32, text: *const u16) {
    static SAID: AtomicU32 = AtomicU32::new(0);
    if text.is_null() || SAID.fetch_add(1, Relaxed) >= 50 {
        return;
    }
    // SAFETY: a text that ends, there for the call.
    let text = unsafe { windows::core::PCWSTR(text).to_string() }.unwrap_or_default();
    tracing::warn!("the upscaler: FSR says ({}): {}", if kind == 0 { "an error" } else { "a warning" }, text.trim_end());
}

/// What one is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct For {
    how: u32,
    drawn: [u32; 2],
    output: [u32; 2],
    headers: Option<u32>,
}

impl For {
    fn of(wanted: &Wanted, picture: &Picture) -> For {
        let most = |a: [u32; 2], b: [u32; 2]| [a[0].max(b[0]), a[1].max(b[1])];
        For { how: wanted.how, drawn: most(wanted.drawn, picture.drawn), output: most(wanted.output, picture.upscaled), headers: wanted.headers }
    }
}

struct Made {
    context: ffx::Context,
    of: For,
    memory: Memory,
    /// When it was used last.
    used: Instant,
}

pub(super) struct Fsr {
    api: &'static Api,
    device: ID3D12Device,
    /// The one that is used is the last.
    made: Vec<Made>,
    /// What could not be made: not tried again with every picture.
    refused: Option<For>,
    versions: Vec<String>,
}

// SAFETY: a context may be used on any thread, by one at a time; whoever has this has it alone.
unsafe impl Send for Fsr {}

impl Fsr {
    pub(super) fn begin(device: &ID3D12Device) -> Result<Fsr, String> {
        let api = ffx::api(ffx::UPSCALES)?;
        let versions = ffx::versions(api, device, UPSCALER);
        if versions.is_empty() {
            return Err("FidelityFX has no upscaler for this card".into());
        }
        Ok(Fsr { api, device: device.clone(), made: Vec::new(), refused: None, versions })
    }

    pub(super) fn line(&self) -> String {
        format!("FSR is there (it has {})", self.versions.join(", "))
    }

    /// Makes the picture large in `list`. `number`: the engine's upscaler, and the how manieth picture of it. `Ok(true)`: with what was before in mind.
    ///
    /// # Safety
    /// `list` is open; shaders may read the pictures at this place of it, and write the output; they stay until the card has run it.
    pub(super) unsafe fn run(&mut self, list: &ID3D12GraphicsCommandList7, wanted: &Wanted, picture: &Picture, of: &Pictures, number: (u64, u64)) -> Result<bool, String> {
        if ffx::gone(&self.device) {
            return Err("the device is gone".into());
        }
        let what = For::of(wanted, picture);
        match self.made.iter().position(|m| m.of == what) {
            Some(n) => {
                let last = self.made.len() - 1;
                self.made.swap(n, last);
            }
            None if self.refused == Some(what) => return Err("FSR cannot be made for these sizes".into()),
            None => {
                let made = self.make(what);
                self.refused = made.is_err().then_some(what);
                self.made.push(made?);
            }
        }
        let made = self.made.last_mut().ok_or("just made")?;
        let anew = picture.anew || made.memory.is_of_another(number);
        let p = picture.sound();
        let one = |t: &Tex, state| Resource::of(&t.resource, DXGI_FORMAT(t.format as i32), state);
        let read = |t: Option<&Tex>| t.map_or(Resource::NONE, |t| one(t, ffx::READ));
        let d = Dispatch {
            header: Header::new(PICTURE),
            list: list.as_raw(),
            resources: [read(Some(of.colour)), read(Some(of.depth)), read(Some(of.motion)), read(of.exposure), Resource::NONE, Resource::NONE, one(of.output, ffx::WRITTEN)],
            jitter: p.jitter,
            motion_scale: p.motion_scale,
            drawn: p.drawn,
            upscaled: p.upscaled,
            sharpens: 0,
            sharpness: 0.0,
            milliseconds: p.milliseconds,
            exposed: p.exposed,
            anew: anew.into(),
            planes: p.planes,
            angle: p.angle,
            metres: p.metres,
            wishes: 0,
        };
        // SAFETY: by contract; a context of its own.
        let said = unsafe { (self.api.dispatch)(&mut made.context, &d.header) };
        made.memory.got(number, said == ffx::DONE);
        // (After it was written into the list: that one was begun before.)
        made.used = Instant::now();
        if said == ffx::DONE { Ok(!anew) } else { Err(format!("FSR refused a picture ({said})")) }
    }

    fn make(&self, of: For) -> Result<Made, String> {
        let mut backend = Backend::of(&self.device);
        let mut headers = Headers { header: Header::new(HEADERS), version: of.headers.unwrap_or_default() };
        if of.headers.is_some() {
            backend.header.next = &mut headers.header;
        }
        let mut d = Create { header: Header { of: UPSCALER, next: &mut backend.header }, how: of.how, drawn: of.drawn, output: of.output, says: Some(says) };
        let mut context = std::ptr::null_mut();
        let began = Instant::now();
        // SAFETY: descriptions that are there for the call.
        let said = unsafe { (self.api.create)(&mut context, &mut d.header, std::ptr::null()) };
        if said != ffx::DONE || context.is_null() {
            return Err(format!("FSR cannot be made for {:?} to {:?} ({said})", of.drawn, of.output));
        }
        let version = ffx::version(self.api, &mut context);
        tracing::info!("the upscaler: FSR {version} made in {} ms: {} (flags {:#x})", began.elapsed().as_millis(), tell_size(of.drawn, of.output), of.how);
        Ok(Made { context, of, memory: Memory::default(), used: Instant::now() })
    }

    /// Lets go of what is not used any more; `none`: nothing is. `through`: whether the card is through with every list begun before a moment.
    pub(super) fn tidy(&mut self, none: bool, through: impl Fn(Instant) -> bool) {
        for n in (0..self.made.len()).rev() {
            if (none || n + 1 < self.made.len()) && through(self.made[n].used) {
                // (Not `swap_remove`: the last one is the one that is used.)
                let mut made = self.made.remove(n);
                // SAFETY: the card is through with the lists it was in, and it is in no other: it is gone from here.
                unsafe { (self.api.destroy)(&mut made.context, std::ptr::null()) };
                tracing::debug!("the upscaler: FSR for {} given back", tell_size(made.of.drawn, made.of.output));
            }
        }
        if none {
            self.refused = None;
        }
    }
}
