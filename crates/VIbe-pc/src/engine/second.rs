//! What Native 2.0 changes in the engine besides all that Native does ([`VIbe_game::settings::second`]): how much the cameras show, the blur of
//! what is far away, the glow of bright places, the colours that the time of day gives the picture, and how sharp surfaces are.
//!
//! Each is the engine's to the last bit until the player asks for something else. Where the engine does these things was first told by the notes
//! that come with CNF (its `settings.md`); every place was then read in the game's program, and the changes are written anew.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

use VIbe_game::hooks::Function;
use VIbe_game::settings::Look;
use VIbe_loader::callhook::{self, Regs};

/// A factor; 1: the engine's own.
struct Times(AtomicU32);

impl Times {
    const fn one() -> Times {
        Times(AtomicU32::new(0x3F80_0000))
    }
    fn get(&self) -> Option<f32> {
        Some(f32::from_bits(self.0.load(Relaxed))).filter(|&times| times != 1.0)
    }
    fn set(&self, times: Option<f64>) {
        self.0.store((times.unwrap_or(1.0) as f32).to_bits(), Relaxed);
    }
}

static WIDER: Times = Times::one();
static FAR_BLUR: Times = Times::one();
static GLOW: Times = Times::one();
static COLOURS: AtomicBool = AtomicBool::new(true);
/// What goes on top of a surface's mip level besides what the upscaler makes of it, and whether anything was chosen.
static SHARPER: AtomicU32 = AtomicU32::new(0);
static OWN_SHARPNESS: AtomicBool = AtomicBool::new(false);

/// What the player wants; nothing: as the engine has it.
pub fn set(what: Look, value: Option<f64>) {
    match what {
        Look::FieldOfView => WIDER.set(value),
        Look::DistanceBlur => FAR_BLUR.set(value),
        Look::Bloom => GLOW.set(value),
        Look::ColourGrading => COLOURS.store(value != Some(0.0), Relaxed),
        Look::Mirage => super::levels::mirages(value != Some(0.0)),
        Look::BouncedLight => super::levels::square(value),
        Look::FastMenus => super::levels::fast_menus(value != Some(0.0)),
        Look::TextureBias => {
            SHARPER.store((value.unwrap_or(0.0) as f32).to_bits(), Relaxed);
            OWN_SHARPNESS.store(value.is_some(), Release);
        }
    }
}

static BASE: AtomicUsize = AtomicUsize::new(0);

/// The engine's function kept at `at`.
macro_rules! engines {
    ($at:expr, $type:ty) => {
        std::mem::transmute::<usize, $type>($at.load(Acquire))
    };
}

// How much the cameras show.

/// Where a view of the gameplay cameras keeps the angle from top to bottom of the picture it hands on, in degrees.
const ANGLE: usize = 0x120;
/// The engine takes no larger one.
const WIDEST: f32 = 130.0;

/// The angle that shows `times` as much from side to side and from top to bottom: each zoom keeps its proportion to the others.
fn wider(angle: f32, times: f32) -> f32 {
    if !(angle > 0.0 && angle < WIDEST) {
        return angle;
    }
    (2.0 * ((angle.to_radians() * 0.5).tan() * times).atan()).to_degrees().min(WIDEST)
}

/// Two kinds of view, each with a function that gives the picture its lens as the last thing done to it. It is a copy: what the view goes on from
/// at the next frame never has the factor, and nothing adds up.
static ENGINES_LENS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

fn lens(kind: usize, view: usize) {
    // SAFETY: the engine's function with its own argument, a view of a gameplay camera on the thread that works it out.
    unsafe {
        let engine = engines!(ENGINES_LENS[kind], extern "system" fn(usize));
        engine(view);
        // (Through the character's eyes an angle the player gave has the say.)
        if let Some(times) = WIDER.get().filter(|_| !super::view_angle::given()) {
            let angle = (view + ANGLE) as *mut f32;
            angle.write(wider(angle.read(), times));
        }
    }
}
extern "system" fn lens_0(view: usize) {
    lens(0, view);
}
extern "system" fn lens_1(view: usize) {
    lens(1, view);
}

/// Multiplies numbers of the engine's, and gives back what to put there afterwards.
///
/// # Safety
/// They are the engine's, and nobody else is at them.
unsafe fn multiply<const N: usize>(at: [usize; N], times: f32) -> [(usize, f32, f32); N] {
    at.map(|at| {
        // SAFETY: by contract.
        let was = unsafe { (at as *const f32).read() };
        // SAFETY: as above.
        unsafe { (at as *mut f32).write(was * times) };
        (at, was, was * times)
    })
}

/// # Safety
/// As [`multiply`]. What the engine has changed meanwhile stays.
unsafe fn put_back(kept: &[(usize, f32, f32)]) {
    for &(at, was, ours) in kept {
        // SAFETY: by contract.
        unsafe {
            if (at as *const f32).read().to_bits() == ours.to_bits() {
                (at as *mut f32).write(was);
            }
        }
    }
}

// The blur of what is far away.

/// How fast the air spreads light: the two rates, which only the function below reads.
const RATES: [usize; 2] = [0x849_B324, 0x849_B328];
static ENGINES_AIR: AtomicUsize = AtomicUsize::new(0);

/// Works out what the programs that draw the air get.
extern "system" fn air() {
    // SAFETY: the engine's function on its own thread; the rates are written before it, on the same thread.
    unsafe {
        let base = BASE.load(Relaxed);
        let kept = FAR_BLUR.get().map(|times| multiply(RATES.map(|at| base + at), times));
        engines!(ENGINES_AIR, extern "system" fn())();
        kept.iter().for_each(|kept| put_back(kept));
    }
}

// The glow, and the colours.

/// How much of the blurred picture goes into every pixel, and how much more where the corners are dark. They are read between the two functions
/// below, once for all the programs that mix it in.
const GLOWS: [usize; 2] = [0xAB4_9760, 0xAB4_9764];
/// The glow's two numbers as they were and as they are now. (One thread goes through all of this.)
static KEPT: [[AtomicU32; 2]; 2] = [const { [const { AtomicU32::new(0) }; 2] }; 2];
static HELD: AtomicBool = AtomicBool::new(false);

static ENGINES_TINT: AtomicUsize = AtomicUsize::new(0);
static ENGINES_BALANCE: AtomicUsize = AtomicUsize::new(0);
static ENGINES_DARK: AtomicUsize = AtomicUsize::new(0);

/// Asks for a tint of what is dark and of what is bright, and for more or less colour.
extern "system" fn tint(layers: usize, wanted: usize) {
    // SAFETY: the engine's function with its own arguments, on the thread that gets a frame's values ready.
    unsafe {
        if COLOURS.load(Relaxed) {
            engines!(ENGINES_TINT, extern "system" fn(usize, usize))(layers, wanted);
        }
        if let Some(times) = GLOW.get() {
            let base = BASE.load(Relaxed);
            for (i, (_, was, now)) in multiply(GLOWS.map(|at| base + at), times).into_iter().enumerate() {
                KEPT[i][0].store(was.to_bits(), Relaxed);
                KEPT[i][1].store(now.to_bits(), Relaxed);
            }
            HELD.store(true, Release);
        }
    }
}

/// The glow has been read.
unsafe extern "C" fn glow_read(_: *mut Regs) {
    if HELD.swap(false, AcqRel) {
        let base = BASE.load(Relaxed);
        let kept = [0, 1].map(|i| (base + GLOWS[i], f32::from_bits(KEPT[i][0].load(Relaxed)), f32::from_bits(KEPT[i][1].load(Relaxed))));
        // SAFETY: the thread that multiplied them.
        unsafe { put_back(&kept) };
    }
}

/// Asks for a balance of white, and for the colour wheels.
extern "system" fn balance(layers: usize, one: usize, other: usize, wheels: usize) {
    if COLOURS.load(Relaxed) {
        // SAFETY: the engine's function, with its own arguments.
        unsafe { engines!(ENGINES_BALANCE, extern "system" fn(usize, usize, usize, usize))(layers, one, other, wheels) };
    }
}

/// The blue of what an eye sees in the dark: its colour and strength, and by what line it goes with the light. A line that is nought everywhere
/// leaves the picture as it is.
extern "system" fn dark(out: *mut [f32; 6], colour: usize, line: usize) {
    // SAFETY: the engine's function, with its own arguments; it gives room for all of it.
    unsafe {
        engines!(ENGINES_DARK, extern "system" fn(*mut [f32; 6], usize, usize))(out, colour, line);
        if !COLOURS.load(Relaxed) {
            (*out)[4] = 0.0;
            (*out)[5] = 0.0;
        }
    }
}

// How sharp surfaces are.

static ENGINES_BIAS: AtomicUsize = AtomicUsize::new(0);

/// By how many mip levels a surface is sharper for an upscaler that draws so many of so many pixels: `log2(drawn / shown) - 1`. The one on top is the
/// engine's taste, and what the player chooses takes its place.
extern "system" fn bias(drawn: i32, shown: i32) -> f32 {
    // SAFETY: the engine's function, with its own arguments.
    let engines = unsafe { engines!(ENGINES_BIAS, extern "system" fn(i32, i32) -> f32)(drawn, shown) };
    if OWN_SHARPNESS.load(Acquire) { engines + 1.0 + f32::from_bits(SHARPER.load(Relaxed)) } else { engines }
}

/// Where the function that gets a frame's values ready goes on after it has read the glow: a call, and what it calls.
const AFTER_GLOW: (usize, usize) = (0x162_F085, 0x540_0190);

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    BASE.store(base, Relaxed);
    /// The read of the glow lies between the two places that change it and put it back.
    const READS: &[(usize, &[u8])] = &[
        (0x162_F063, &[0xE8, 0x18, 0x80, 0x35, 0xFF]),
        (0x162_F070, &[0xC5, 0xFB, 0x10, 0x0D, 0xE8, 0xA6, 0x51, 0x09]),
        // And the two rates are read where the air is worked out.
        (0x545_CE43, &[0xC5, 0xFA, 0x10, 0x25, 0xDD, 0xE4, 0x03, 0x03]),
        (0x545_CFF8, &[0xC5, 0xFB, 0x10, 0x15, 0x20, 0xE3, 0x03, 0x03]),
    ];
    for &(rva, code) in READS {
        // SAFETY: by contract the program is mapped, and these lie in its code.
        if unsafe { std::slice::from_raw_parts((base + rva) as *const u8, code.len()) } != code {
            return Err(format!("the engine: Native 2.0's: other code at +{rva:#x}"));
        }
    }
    let at = |rva, entry| Function { rva, entry, rip_relative: &[] };
    const LENS: &[u8] = &[0xC7, 0x81, 0x54, 0x01, 0, 0, 0, 0, 0, 0];
    const AIR: &[u8] = &[0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
    const TINT: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28];
    const BALANCE: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20];
    const DARK: &[u8] = &[0xC5, 0xF8, 0x28, 0x02, 0xC5, 0xF8, 0x13, 0x01];
    const BIAS: &[u8] = &[0x48, 0x83, 0xEC, 0x28, 0xC5, 0xFA, 0x2A, 0xC1];
    // SAFETY: by contract; the signatures are read in the engine's code.
    unsafe {
        super::before(base, &at(0x421_2220, LENS), lens_0 as *const () as usize, &ENGINES_LENS[0], "a camera's lens")?;
        super::before(base, &at(0x420_C630, LENS), lens_1 as *const () as usize, &ENGINES_LENS[1], "another camera's lens")?;
        super::before(base, &at(0x545_BFA0, AIR), air as *const () as usize, &ENGINES_AIR, "the air")?;
        super::before(base, &at(0x98_7080, TINT), tint as *const () as usize, &ENGINES_TINT, "the tint")?;
        super::before(base, &at(0x1F8_E190, BALANCE), balance as *const () as usize, &ENGINES_BALANCE, "the balance of white")?;
        super::before(base, &at(0x25F_2A30, DARK), dark as *const () as usize, &ENGINES_DARK, "the blue of the dark")?;
        super::before(base, &at(0x28F_19D0, BIAS), bias as *const () as usize, &ENGINES_BIAS, "how sharp surfaces are")?;
        // The rays of bounced light go by numbers that began again after 32 frames, seen as a flicker in a room that stands still. The engine has a
        // longer row for another way to draw (65536), and takes it from here on. Nothing else reads the count.
        super::change(base, 0x22_A4A1, &[0x1F, 0, 0, 0], &[0xFF, 0xFF, 0, 0], "how soon the chance of bounced light repeats")?;
        callhook::redirect_call(base + AFTER_GLOW.0, base + AFTER_GLOW.1, glow_read).map_err(|e| format!("the engine: the glow at +{:#x}: {e}", AFTER_GLOW.0))
    }
}

#[cfg(test)]
#[path = "second_tests.rs"]
mod tests;
