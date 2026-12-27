//! Upscalers for a PC in the place of AMD's library for the smaller console (`docs/PC_SYSTEM.md`, "Upscalers"). The engine asks that for four things:
//! make an upscaler, end it, answer a question about it, and make a picture large. When the player wants one of ours, the engine goes that way
//! ([`crate::engine::upscaler`]), and these four are ours: they read what it says ([`described`]), have the renderer give them its list and our
//! textures ([`crate::render::upscale`]) and have DLSS do it ([`dlss`], through NVIDIA's NGX, [`ngx`]), AMD's FSR ([`fsr`]) or Intel's XeSS ([`xess`]); or
//! Ray Reconstruction in the place of DLSS, if the player wants that and the engine's surfaces are known of the picture ([`crate::render::rr`]).
//!
//! Made of larp's (`crates/larp-gpu/src/dlss.rs` on `prior-base`; GPL-3.0-or-later).
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12GraphicsCommandList7};
use windows::core::Interface;

mod described;
mod dlss;
pub(crate) mod ffx;
mod fsr;
pub(crate) mod int8;
mod ngx;
pub(crate) mod xess;

use crate::engine::upscaler::{Who, who};
use crate::render::{Named, Renderer, framegen, rr, textures::Tex};
use described::{DONE, Description, FAILED, NEAR_IS_ONE, NO_SENSE, NOT_KNOWN, PICTURE, Picture, UPSCALER, Wanted};
use dlss::{Dlss, Kind, Objects};
use fsr::Fsr;
use xess::Xess;

/// So many pictures one after the other that could not be made: the engine does it itself again.
const TOO_MANY: u32 = 60;

/// One of ours, once it was begun.
enum Maker {
    Dlss(Dlss),
    Fsr(Fsr),
    Xess(Xess),
}

impl Maker {
    fn begin(who: Who, device: &ID3D12Device) -> Result<Maker, String> {
        match who {
            Who::Engine => Err("the engine's own needs nobody".into()),
            Who::Dlss => Dlss::begin(device, &folder().map_err(|e| e.to_string())?).map(Maker::Dlss),
            Who::Fsr => Fsr::begin(device).map(Maker::Fsr),
            Who::Xess => Xess::begin(device).map(Maker::Xess),
        }
    }

    fn line(&self) -> String {
        match self {
            Maker::Dlss(dlss) => dlss.line(),
            Maker::Fsr(fsr) => fsr.line(),
            Maker::Xess(xess) => xess.line(),
        }
    }
}

struct Place {
    made: Mutex<Option<Maker>>,
    /// Whether it could be begun.
    begun: OnceLock<Result<(), String>>,
    /// It could be begun, and then did not do it.
    gave_up: AtomicBool,
}

/// Of each of ours ([`Who::OURS`]).
static PLACES: [Place; 3] = [const { Place { made: Mutex::new(None), begun: OnceLock::new(), gave_up: AtomicBool::new(false) } }; 3];

/// (None of ours is asked where the engine does it itself; what is asked all the same is DLSS's.)
fn place(of: Who) -> &'static Place {
    &PLACES[(of as usize).saturating_sub(1)]
}

static MADE: AtomicU64 = AtomicU64::new(0);
static PICTURES: AtomicU64 = AtomicU64::new(0);
static BEGAN_ANEW: AtomicU64 = AtomicU64::new(0);
static MISSED: AtomicU64 = AtomicU64::new(0);
static MISSED_NOW: AtomicU32 = AtomicU32::new(0);
static LAST: Mutex<([u32; 2], [u32; 2])> = Mutex::new(([0; 2], [0; 2]));

/// The size the last picture was drawn at, and the one it was made to.
pub(crate) fn sizes() -> Option<([u32; 2], [u32; 2])> {
    let last = *lock(&LAST);
    (last.0[0] != 0).then_some(last)
}

/// Ray Reconstruction: whether the player wants it, and whether there is one.
static WANTS_RAYS: AtomicBool = AtomicBool::new(false);
static RECONSTRUCTS: OnceLock<Result<(), String>> = OnceLock::new();

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether this one of ours can do it.
pub(crate) fn ready(who: Who) -> bool {
    matches!(place(who).begun.get(), Some(Ok(()))) && !place(who).gave_up.load(Relaxed)
}

/// Whether it can be chosen: its files are there, as far as anybody can see without loading them, and it did not fail to begin.
pub(crate) fn there(who: Who) -> bool {
    let files = match who {
        Who::Engine | Who::Dlss => true,
        Who::Fsr => ffx::there(ffx::UPSCALES),
        Who::Xess => xess::there(),
    };
    files && !matches!(place(who).begun.get(), Some(Err(_)))
}

/// The folder with the models: beside the program (`scripts/get-runtimes.ps1` puts it there), or another.
pub(crate) fn folder() -> std::io::Result<std::path::PathBuf> {
    match std::env::var_os("VIbe_DLSS_PATH").filter(|p| !p.is_empty()) {
        Some(path) => Ok(path.into()),
        None => Ok(std::env::current_exe()?.with_file_name("dlss")),
    }
}

/// Finds one of ours, unless that was done; the error says why there is none. The card's device is there. (Asked for again, it is tried again.)
pub(crate) fn prepare(who: Who) -> Result<(), String> {
    let done = place(who).begun.get_or_init(|| {
        let device = crate::render::device().ok_or("there is no card yet")?;
        let made = Maker::begin(who, device)?;
        tracing::info!("the upscaler: {}", made.line());
        if let Maker::Dlss(dlss) = &made {
            let _ = RECONSTRUCTS.set(dlss.reconstructs());
        }
        *lock(&place(who).made) = Some(made);
        Ok(())
    });
    if done.is_ok() && place(who).gave_up.swap(false, Relaxed) {
        MISSED_NOW.store(0, Relaxed);
    }
    done.clone()
}

/// The same for Ray Reconstruction, which comes with it.
pub(crate) fn prepare_rays() -> Result<(), String> {
    prepare(Who::Dlss)?;
    RECONSTRUCTS.get().cloned().unwrap_or(Ok(()))
}

/// Ray Reconstruction is to make DLSS's pictures, or not. A run that began without it goes on without: what the engine traces for it, and with which
/// programs, is settled before the engine runs ([`begin_rays`]).
pub(crate) fn wants_rays(on: bool) {
    WANTS_RAYS.store(on, Relaxed);
    if on && ready(Who::Dlss) && !rr::on() {
        tracing::info!("the upscaler: Ray Reconstruction counts from the next start on");
    }
}

/// Ray Reconstruction is made ready if the player wants it. Before the engine runs.
pub(crate) fn begin_rays() {
    if !WANTS_RAYS.load(Relaxed) {
        return;
    }
    let done = prepare_rays().and_then(|()| rr::start(crate::render::device().ok_or("there is no card yet")?));
    if let Err(why) = done {
        tracing::warn!("the upscaler: no Ray Reconstruction in this run: {why}. DLSS makes the picture large");
    }
}

/// Whether it is to make them now.
fn reconstructs() -> bool {
    WANTS_RAYS.load(Relaxed) && rr::on() && who() == Who::Dlss
}

/// One that the engine made.
struct Its {
    /// Told apart for good.
    number: u64,
    wanted: Wanted,
    pictures: AtomicU64,
    /// Where its first pictures were drawn in their pixels, for the log: that has to change from one to the next.
    jitters: Mutex<Vec<[f32; 2]>>,
}

/// So many of them are written down.
const JITTERS: usize = 8;

/// One more of the first pictures: all of them, with the last one.
fn jitters(so_far: &mut Vec<[f32; 2]>, jitter: [f32; 2]) -> Option<String> {
    if so_far.len() >= JITTERS {
        return None;
    }
    so_far.push(jitter);
    (so_far.len() == JITTERS).then(|| so_far.iter().map(|[x, y]| format!("({x:.3}, {y:.3})")).collect::<Vec<_>>().join(" "))
}

/// Runs one of the four: nothing unwinds into the engine.
fn answer(f: impl FnOnce() -> u32) -> u32 {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(FAILED)
}

fn not_known(d: Description) -> u32 {
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::warn!("the upscaler: the engine asks for {:#x}, which is not known", d.of());
    }
    NOT_KNOWN
}

/// `ffxCreateContext`. (The engine does not look at the answer.)
extern "system" fn make(to: *mut *mut Its, d: *const u8, _memory: *const c_void) -> u32 {
    answer(|| {
        // SAFETY: the engine's description.
        let Some(d) = (unsafe { Description::at(d) }).filter(|_| !to.is_null()) else { return NO_SENSE };
        if d.of() != UPSCALER {
            return not_known(d);
        }
        let its = Its { number: MADE.fetch_add(1, Relaxed) + 1, wanted: Wanted::of(d), pictures: AtomicU64::new(0), jitters: Mutex::default() };
        let Wanted { how, drawn: [w, h], output: [out_w, out_h], .. } = its.wanted;
        tracing::info!("the upscaler: the engine makes one for up to {w}x{h} to {out_w}x{out_h} ({how:#x})");
        rr::anew("the engine makes its upscaler");
        // SAFETY: the engine's place for it.
        unsafe { to.write(Box::into_raw(Box::new(its))) };
        DONE
    })
}

/// `ffxDestroyContext`. (What DLSS made for it stays for the next one: [`dlss`].)
extern "system" fn end(at: *mut *mut Its, _memory: *const c_void) -> u32 {
    // SAFETY: the engine's place, with what `make` wrote there.
    let its = if at.is_null() { std::ptr::null_mut() } else { unsafe { at.replace(std::ptr::null_mut()) } };
    if its.is_null() {
        return NO_SENSE;
    }
    rr::anew("the engine gives its upscaler up");
    // SAFETY: of `make`, and ended once.
    drop(unsafe { Box::from_raw(its) });
    DONE
}

/// `ffxQuery`.
extern "system" fn ask(_of: *mut *mut Its, d: *mut u8) -> u32 {
    // SAFETY: the engine's description.
    let Some(d) = (unsafe { Description::at(d) }) else { return NO_SENSE };
    // SAFETY: with the engine's places for the answer.
    match unsafe { described::answer(d) } {
        NOT_KNOWN => not_known(d),
        code => code,
    }
}

/// `ffxDispatch`.
extern "system" fn picture(of: *mut *mut Its, d: *const u8) -> u32 {
    answer(|| {
        // SAFETY: the engine's description, and its place with what `make` wrote there.
        let (d, its) = unsafe { (Description::at(d), of.as_ref().and_then(|its| its.as_ref())) };
        let (Some(d), Some(its)) = (d, its) else { return NO_SENSE };
        if d.of() != PICTURE {
            return not_known(d);
        }
        match enlarge(its, &Picture::of(d)) {
            Ok(()) => {
                MISSED_NOW.store(0, Relaxed);
                DONE
            }
            Err(why) => {
                missed(&why);
                FAILED
            }
        }
    })
}

/// A picture that was not made: the output keeps what it had.
fn missed(why: &str) {
    if MISSED.fetch_add(1, Relaxed) == 0 {
        tracing::warn!("the upscaler: a picture was not made: {why} (said once, and counted)");
    }
    if MISSED_NOW.fetch_add(1, Relaxed) + 1 == TOO_MANY && !place(who()).gave_up.swap(true, Relaxed) {
        tracing::error!("the upscaler: {TOO_MANY} pictures one after the other were not made: {why}. The engine does it itself again");
    }
}

/// How a texture is, for the log.
fn told(t: Option<&Tex>) -> String {
    t.map_or("none".into(), |t| format!("{}x{} (format {})", t.title.width, t.title.height, t.format))
}

/// Whether `what` has room for a picture of `size`.
fn holds(what: &str, t: &Tex, size: [u32; 2]) -> Result<(), String> {
    let [w, h] = size;
    if t.title.samples == 1 && t.title.width >= w.into() && t.title.height >= h && w.min(h) > 0 {
        Ok(())
    } else {
        Err(format!("{what} is {}, and {w}x{h} is wanted of it", told(Some(t))))
    }
}

/// How a picture came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Made {
    /// With the pictures before it in mind.
    pub(crate) went_on: bool,
    /// By Ray Reconstruction; else by DLSS.
    pub(crate) by_rays: bool,
}

fn enlarge(its: &Its, p: &Picture) -> Result<(), String> {
    let number = (its.number, its.pictures.fetch_add(1, Relaxed) + 1);
    let by_rays = reconstructs();
    let named = Named { read: [p.colour, p.depth, p.motion, p.exposure], written: p.output };
    let mut copies = None;
    let (made, in_list) = crate::render::upscale(p.list, &named, |r, read| by_rays.then(|| planned(&its.wanted, p, r, read, number)), |list, read, output, plan| {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            let [colour, depth, motion, exposure] = read.map(told);
            tracing::info!("the upscaler: the engine hands over: colour {colour}, depth {depth}, motion {motion}, exposure {exposure}, output {}; {p:?}", told(Some(output)));
        }
        if let (true, [_, Some(depth), Some(motion), _]) = (framegen::on(), read) {
            // SAFETY: an open list both are at home for, which keeps them.
            copies = unsafe { framegen::copies(list, &depth.resource, &motion.resource) }.inspect_err(|why| framegen::failed(why)).ok();
        }
        let mut made = lock(&place(who()).made);
        // SAFETY: a list of ours that is open, and textures in it as shaders read and write them, which stay until the card has run it.
        unsafe { record(made.as_mut().ok_or("the upscaler was not begun")?, list, &its.wanted, p, read, output, plan, number) }
    })?;
    if let Some(copies) = copies {
        let is = |what: u32| its.wanted.how & what != 0;
        let said = framegen::Said {
            render: p.drawn,
            motion_size: if is(described::MOTION_OF_OUTPUT) { p.upscaled } else { p.drawn },
            motion_scale: p.motion_scale,
            jitter: p.jitter,
            reset: p.anew,
            planes: p.planes,
            fov: p.angle,
            depth_inverted: is(NEAR_IS_ONE),
            motion_jittered: is(described::MOTION_WITH_JITTER),
        };
        framegen::recorded(in_list, copies, said);
    }
    if let Some(all) = jitters(&mut lock(&its.jitters), p.jitter) {
        tracing::info!("the upscaler: its first {JITTERS} pictures were drawn so far off their pixels' middles: {all}");
    }
    PICTURES.fetch_add(1, Relaxed);
    BEGAN_ANEW.fetch_add(u64::from(!made.went_on), Relaxed);
    *lock(&LAST) = (p.drawn, p.upscaled);
    Ok(())
}

/// What Ray Reconstruction is to know besides of the picture `number`, or why it cannot make it. On the thread that hands the picture over: the engine's
/// camera is that one's.
fn planned(wanted: &Wanted, p: &Picture, r: &Renderer, read: [Option<&Arc<Tex>>; 4], number: (u64, u64)) -> Result<rr::Plan, String> {
    let [_, Some(depth), Some(motion), _] = read else { return Err("nothing is known of the picture's depth or motion".into()) };
    let is = |what: u32| wanted.how & what != 0;
    let sound = p.sound();
    let asked = rr::Asked {
        context: number.0 as usize,
        hdr: is(described::BRIGHT),
        objects: [p.depth, p.motion],
        depth,
        motion,
        motion_scale: sound.motion_scale,
        motion_at_output: is(described::MOTION_OF_OUTPUT),
        motion_jittered: is(described::MOTION_WITH_JITTER),
        jitter: sound.jitter,
        render: p.drawn,
        output: p.upscaled,
        planes: p.planes,
        angle: p.angle,
        inverted: is(NEAR_IS_ONE),
        reset: p.anew,
    };
    rr::plan(r, &asked)
}

/// What a picture is made of, and where it goes.
#[derive(Clone, Copy)]
struct Pictures<'a> {
    colour: &'a Tex,
    depth: &'a Tex,
    motion: &'a Tex,
    exposure: Option<&'a Tex>,
    output: &'a Tex,
}

/// For the log.
fn tell_size([w, h]: [u32; 2], [out_w, out_h]: [u32; 2]) -> String {
    format!("{w}x{h} to {out_w}x{out_h}")
}

/// Has whoever is to do it make the picture large; of DLSS, Ray Reconstruction if it is to and what it needs besides was found (`plan`), and DLSS if it is
/// not to or does not.
///
/// # Safety
/// `list` is open, shaders may read the textures of `read` in it (the colours, depth, motion, exposure) and the surfaces, and write `output`, and all of
/// them stay until the card has run it.
#[expect(clippy::too_many_arguments, reason = "all that belongs to one picture")]
unsafe fn record(
    maker: &mut Maker,
    list: &ID3D12GraphicsCommandList7,
    wanted: &Wanted,
    p: &Picture,
    read: [Option<&Tex>; 4],
    output: &Tex,
    plan: Option<Result<&rr::Plan, &str>>,
    number: (u64, u64),
) -> Result<Made, String> {
    let [Some(colour), Some(depth), Some(motion), exposure] = read else {
        let [colour, depth, motion, _] = read.map(told);
        return Err(format!("nothing is known of a picture it reads (colour {colour}, depth {depth}, motion {motion})"));
    };
    holds("the picture", colour, p.drawn)?;
    holds("the depth", depth, p.drawn)?;
    holds("the motion", motion, if wanted.how & described::MOTION_OF_OUTPUT != 0 { p.upscaled } else { p.drawn })?;
    holds("the output", output, p.upscaled)?;
    if !output.written() {
        return Err("shaders may not write its output".into());
    }
    let of = Pictures { colour, depth, motion, exposure, output };
    let dlss = match maker {
        Maker::Dlss(dlss) => dlss,
        // SAFETY: by contract.
        Maker::Fsr(fsr) => return unsafe { fsr.run(list, wanted, p, &of, number) }.map(|went_on| Made { went_on, by_rays: false }),
        // SAFETY: by contract.
        Maker::Xess(xess) => return unsafe { xess.run(list, wanted, p, &of, number) }.map(|went_on| Made { went_on, by_rays: false }),
    };
    let raw = |t: &Tex| t.resource.as_raw();
    let or_none = |t: Option<&Tex>| t.map_or(std::ptr::null_mut(), raw);
    let objects = Objects { colour: raw(colour), depth: raw(depth), motion: raw(motion), exposure: or_none(exposure), output: raw(output) };
    if let Some(plan) = plan {
        let made = plan.map_err(str::to_owned).and_then(|plan| {
            // (Its views of them are free once the card is through: `plan` is there until this list is written, and its textures some frames longer.)
            let guides = plan.record(list)?;
            // SAFETY: by contract; ours are at home, where shaders may read them.
            let went_on = unsafe { dlss.run(list.as_raw(), wanted, p, objects, Some(&guides), number) }.inspect_err(|_| rr::refused())?;
            rr::made(&guides);
            Ok(went_on)
        });
        rr::has_it(made.is_ok());
        match made {
            Ok(went_on) => return Ok(Made { went_on, by_rays: true }),
            Err(why) => rr::left(&why),
        }
    } else {
        rr::has_it(false);
    }
    // SAFETY: by contract.
    unsafe { dlss.run(list.as_raw(), wanted, p, objects, None, number) }.map(|went_on| Made { went_on, by_rays: false })
}

/// One of ours by itself, for a test that has a card ([`crate::render`]'s `upscale_tests`).
#[cfg(test)]
pub(crate) struct Trial(Maker, u64);

#[cfg(test)]
impl Trial {
    pub(crate) fn begin(device: &ID3D12Device) -> Result<Trial, String> {
        let models = std::env::var_os("VIbe_DLSS_PATH").ok_or("VIbe_DLSS_PATH: the folder with nvngx_dlss.dll")?;
        let dlss = Dlss::begin(device, models.as_ref())?;
        println!("{}", dlss.line());
        Ok(Trial(Maker::Dlss(dlss), 0))
    }

    /// Another than DLSS, whose files the environment names as for the game.
    pub(crate) fn of(who: Who, device: &ID3D12Device) -> Result<Trial, String> {
        let made = Maker::begin(who, device)?;
        println!("{}", made.line());
        Ok(Trial(made, 0))
    }

    /// What is said of the next picture, of something that does not move. `sizes`: drawn, and made of it.
    fn said(sizes: [[u32; 2]; 2], jitter: [f32; 2]) -> (Wanted, Picture) {
        let [drawn, output] = sizes;
        let d = described::tests::Written::new(PICTURE).with(0x168, jitter).with(0x170, [1.0f32; 2]).with(0x178, sizes).with(0x190, [16.7f32, 1.0]);
        let d = d.with(0x19C, [10000.0f32, 0.15, 50f32.to_radians()]);
        // SAFETY: there for the call.
        let p = Picture::of(unsafe { Description::at(d.at()) }.expect("a description"));
        // (No objects of the engine's: none may be looked up.)
        let p = Picture { depth: 0, motion: 0, ..p };
        (Wanted { how: described::BRIGHT | described::NEAR_IS_ONE, drawn, output, headers: None }, p)
    }

    /// What Ray Reconstruction is to know of the next picture. `upscaler`: the how manieth of the engine's.
    pub(crate) fn plan(&self, r: &Renderer, read: [Option<&Arc<Tex>>; 4], sizes: [[u32; 2]; 2], jitter: [f32; 2], upscaler: u64) -> Result<rr::Plan, String> {
        let (wanted, p) = Self::said(sizes, jitter);
        planned(&wanted, &p, r, read, (upscaler, self.1 + 1))
    }

    /// The next picture.
    ///
    /// # Safety
    /// As for [`record`].
    #[expect(clippy::too_many_arguments, reason = "all that belongs to one picture")]
    pub(crate) unsafe fn picture(
        &mut self,
        list: &ID3D12GraphicsCommandList7,
        read: [Option<&Tex>; 4],
        output: &Tex,
        sizes: [[u32; 2]; 2],
        jitter: [f32; 2],
        plan: Option<Result<&rr::Plan, &str>>,
        upscaler: u64,
    ) -> Result<Made, String> {
        self.1 += 1;
        let (wanted, p) = Self::said(sizes, jitter);
        // SAFETY: by contract.
        unsafe { record(&mut self.0, list, &wanted, &p, read, output, plan, (upscaler, self.1)) }
    }

    /// Whether there is Ray Reconstruction, or why not.
    pub(crate) fn reconstructs(&self) -> Result<(), String> {
        let Maker::Dlss(dlss) = &self.0 else { return Err("only DLSS has it".into()) };
        dlss.reconstructs()
    }

    /// Everything goes; the card is through with it.
    pub(crate) fn end(mut self) {
        tidy(&mut self.0, |_| true, |_| true);
    }
}

/// Ours, in the place of AMD's.
pub(crate) fn imports() -> Vec<crate::system::Ours> {
    const LIBRARY: &str = "amd_fidelityfx_loader_xbox.dll";
    vec![
        (LIBRARY, "ffxCreateContext", make as *const () as usize),
        (LIBRARY, "ffxDestroyContext", end as *const () as usize),
        (LIBRARY, "ffxQuery", ask as *const () as usize),
        (LIBRARY, "ffxDispatch", picture as *const () as usize),
    ]
}

/// A frame is over. `through`: whether the card is through with every list begun before a moment.
pub(crate) fn frame(through: impl Fn(Instant) -> bool) {
    let (by_rays, now) = (reconstructs(), who());
    for (of, place) in Who::OURS.into_iter().zip(&PLACES) {
        // (Somebody is making one just now: another time.)
        let mut made = match place.made.try_lock() {
            Ok(made) => made,
            Err(TryLockError::Poisoned(made)) => made.into_inner(),
            Err(TryLockError::WouldBlock) => continue,
        };
        if let Some(made) = &mut *made {
            tidy(made, |kind| of != now || kind == Kind::RayReconstruction && !by_rays, &through);
        }
    }
}

/// Lets go of what is not used any more: `none` is of a kind for which that says so. (FSR and XeSS have the first kind only.)
fn tidy(made: &mut Maker, none: impl Fn(Kind) -> bool, through: impl Fn(Instant) -> bool) {
    match made {
        Maker::Dlss(dlss) => dlss.tidy(none, through),
        Maker::Fsr(fsr) => fsr.tidy(none(Kind::Dlss), through),
        Maker::Xess(xess) => xess.tidy(none(Kind::Dlss), through),
    }
}

/// For the log.
pub(crate) fn line() -> Option<String> {
    let [pictures, missed] = [&PICTURES, &MISSED].map(|n| n.load(Relaxed));
    (pictures + missed > 0).then(|| {
        let ([w, h], [out_w, out_h]) = *lock(&LAST);
        let by = match who() {
            Who::Engine => "the engine's own now, another before",
            ours => ours.name(),
        };
        let anew = BEGAN_ANEW.load(Relaxed);
        let rays = rr::line().map(|line| format!("; {line}"));
        format!("the upscaler: {by}, last {w}x{h} to {out_w}x{out_h}: {pictures} pictures, {anew} of them without the one before; {missed} not made{}", rays.unwrap_or_default())
    })
}

#[cfg(test)]
mod tests {
    use super::described::tests::Written;
    use super::*;

    #[test]
    fn the_first_pictures_places_are_told_once() {
        let mut so_far = Vec::new();
        let said: Vec<_> = (0..3 * JITTERS).filter_map(|n| jitters(&mut so_far, [n as f32 / 8.0, -0.25]).map(|all| (n, all))).collect();
        let [(when, all)] = &said[..] else { panic!("{said:?}") };
        assert!(*when == JITTERS - 1 && all.starts_with("(0.000, -0.250) (0.125, -0.250)") && all.ends_with("(0.875, -0.250)"), "{all}");
    }

    #[test]
    fn the_engine_makes_asks_and_ends_one() {
        let mut its: *mut Its = std::ptr::null_mut();
        let d = Written::new(UPSCALER).with(0x10, 9u32).with(0x14, [1920u32, 1088, 3840, 2160]);
        assert_eq!(make(&mut its, d.at(), std::ptr::null()), DONE);
        // SAFETY: just made.
        let first = unsafe { &*its };
        assert_eq!((first.wanted.drawn, first.wanted.output), ([1920, 1088], [3840, 2160]));
        let mut places = 0i32;
        let q = Written::new(0x1_0004).with(0x10, [1920u32, 3840]).with(0x18, &raw mut places);
        assert_eq!((ask(&mut its, q.at().cast_mut()), places), (DONE, 32));
        // What it does not know, and nothing.
        assert_eq!(ask(&mut its, Written::new(0x2_0000).at().cast_mut()), NOT_KNOWN);
        assert_eq!(make(&mut its, Written::new(0x2_0000).at(), std::ptr::null()), NOT_KNOWN);
        assert_eq!([make(std::ptr::null_mut(), d.at(), std::ptr::null()), picture(&mut its, std::ptr::null()), picture(std::ptr::null_mut(), d.at())], [NO_SENSE; 3]);
        // A picture without a renderer is one that was not made, and nothing worse.
        assert_eq!(picture(&mut its, Written::new(PICTURE).at()), FAILED);
        assert_eq!(end(&mut its, std::ptr::null()), DONE);
        assert!(its.is_null());
        assert_eq!([end(&mut its, std::ptr::null()), picture(&mut its, Written::new(PICTURE).at())], [NO_SENSE; 2]);
    }
}
