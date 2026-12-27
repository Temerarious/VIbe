//! Who makes the picture as large as the screen: the engine's own upscaler, or one of ours ([`crate::upscaler`]) that the player wants (`upscaler` in the
//! settings).
//!
//! The engine has two ways to its large picture. Its own upscaler (6) it always takes on the larger console. The other one (7) is AMD's library on the
//! smaller console, which nobody has on a PC: it hands over the drawn picture, depth, motion, exposure and everything else an upscaler wants in one
//! call. So where one of ours is to do it, the engine is told 7 and finds ours in the place of AMD's functions. In every other case it is told 6.
//!
//! On that way it asks how large it is to draw. The larger console's answer is the whole output; here it is the part the player wants.
//!
//! The choice is taken where the engine takes its own settings: when it first asks, and whenever it makes its pictures anew, for which it asks for all
//! the sizes again. Between two of those it always gets the same answer. A change has it make them anew: a request as its own settings raise it, on the
//! thread that draws, as that begins a frame. (That thread looks for a request twice at a frame's end, before and after it lets the game's next frame go.
//! One it finds only the second time tears the pictures down while the next frame is made with them.)
//!
//! What is known of all this was found for larp (`crates/larp-gpu/src/dlss.rs`, `apps/larp/src/hooks.rs` on `prior-base`; GPL-3.0-or-later).
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};

use VIbe_game::hooks::Hooks;

/// The engine's own numbers for its two ways.
const OWN_WAY: u32 = 6;
const LIBRARYS_WAY: u32 = 7;
/// What the engine must have found of its device for the second one.
const ABLE: u8 = 0x40;

/// Who does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    /// The engine itself.
    Engine,
    Dlss,
    Fsr,
    Xess,
}

impl Who {
    /// Ours.
    pub(crate) const OURS: [Who; 3] = [Who::Dlss, Who::Fsr, Who::Xess];

    /// By its number, which is also that of the setting.
    pub(crate) fn of(number: u32) -> Option<Who> {
        [Who::Engine, Who::Dlss, Who::Fsr, Who::Xess].get(number as usize).copied()
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Who::Engine => "the engine's own",
            Who::Dlss => "DLSS",
            Who::Fsr => "FSR",
            Who::Xess => "XeSS",
        }
    }
}

/// What the player wants, or what the engine was told.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Choice {
    who: Who,
    /// The part of the output's width and height that is drawn. (Of the engine's own upscaler that is not ours to say: nought.)
    part: f32,
}

const ENGINES: Choice = Choice { who: Who::Engine, part: 0.0 };

/// Nothing was said yet.
const NONE: u64 = u64::MAX;

impl Choice {
    fn word(self) -> u64 {
        (self.who as u64) << 32 | u64::from(self.part.to_bits())
    }

    fn of(word: u64) -> Choice {
        Choice { who: Who::of((word >> 32) as u32).unwrap_or(Who::Engine), part: f32::from_bits(word as u32) }
    }
}

/// The part of the output that is drawn if the player says nothing.
/// (Two thirds, "quality": the hand-out's.)
const USUAL: f32 = 2.0 / 3.0;

/// What the player wants.
static WANTS: AtomicU32 = AtomicU32::new(Who::Engine as u32);
/// Nobody said it: the card has a say, once it is there ([`usual`]).
static BY_CARD: AtomicBool = AtomicBool::new(false);
static PART: AtomicU64 = AtomicU64::new(USUAL.to_bits() as u64);
/// What the engine was told last ([`Choice::word`]).
static TOLD: AtomicU64 = AtomicU64::new(NONE);

/// One of ours is to do it, or the engine itself; as soon as that is possible. `said`: the player says so.
pub(crate) fn wants(who: Who, said: bool) {
    BY_CARD.store(!said, Relaxed);
    let who = if said || crate::render::device().is_none() { who } else { usual(who, card()) };
    WANTS.store(who as u32, Relaxed);
}

fn wanted() -> Who {
    Who::of(WANTS.load(Relaxed)).unwrap_or(Who::Engine)
}

/// Who it is if the player says nothing, once the card is there.
pub(crate) fn if_nothing_is_said(before: Who) -> Who {
    if crate::render::device().is_none() { before } else { usual(before, card()) }
}

/// Whether the card is one that DLSS runs on, and whether FSR's files are there.
fn card() -> [bool; 2] {
    [crate::render::has_dlss(), crate::upscaler::there(Who::Fsr)]
}

/// The one to begin with: `before` (DLSS where its files are, or the engine's own) on a card that DLSS runs on, FSR on the others if it is there.
fn usual(before: Who, [dlss, fsr]: [bool; 2]) -> Who {
    if !dlss && fsr { Who::Fsr } else { before }
}

/// So large a part of the output's width and height is to be drawn for ours.
pub(crate) fn wants_part(part: Option<f32>) {
    PART.store(part.filter(|p| (0.2..=1.0).contains(p)).unwrap_or(USUAL).to_bits().into(), Relaxed);
}

/// The card is there: what the player wants is made ready.
pub(crate) fn begins() {
    if BY_CARD.load(Relaxed) {
        wants(wanted(), false);
    }
    let who = wanted();
    if who == Who::Engine {
        return;
    }
    match crate::upscaler::prepare(who) {
        Ok(()) if who == Who::Dlss => crate::upscaler::begin_rays(),
        Ok(()) => {}
        Err(why) => tracing::warn!("the upscaler: there is no {}: {why}. The engine's own makes the picture large", who.name()),
    }
}

/// What the player wants, as far as it can be had.
fn possible() -> Choice {
    let who = wanted();
    if who != Who::Engine && crate::upscaler::ready(who) {
        Choice { who, part: f32::from_bits(PART.load(Relaxed) as u32) }
    } else {
        ENGINES
    }
}

/// What the engine is told, from its first question on.
fn told() -> Choice {
    let now = possible().word();
    Choice::of(match TOLD.compare_exchange(NONE, now, AcqRel, Acquire) {
        Ok(_) => now,
        Err(before) => before,
    })
}

/// Who does it as far as the engine knows.
pub(crate) fn who() -> Who {
    let word = TOLD.load(Acquire);
    if word == NONE { Who::Engine } else { Choice::of(word).who }
}

/// Whether that is one of ours.
pub(crate) fn ours() -> bool {
    who() != Who::Engine
}

/// Which way the engine goes that would go `engine` by itself.
fn way(engine: u32, able: bool, ours: bool) -> u32 {
    match engine {
        OWN_WAY | LIBRARYS_WAY if ours && able => LIBRARYS_WAY,
        LIBRARYS_WAY => OWN_WAY,
        other => other,
    }
}

/// The engine makes its pictures in halves, quarters and sixteenths of the size it draws, rounded down, and counts the squares of 16 pixels in them,
/// rounded up: a part of the output is a whole number of these. (The whole output is what it is, as on the console.)
const SQUARE: i32 = 16;

fn drawn([width, height]: [i32; 2], part: f32) -> [i32; 2] {
    if part >= 1.0 {
        return [width, height];
    }
    let side = |output: i32| {
        let squares = (f64::from(output) * f64::from(part) / f64::from(SQUARE)).round() as i32;
        squares.min(output / SQUARE).max(1) * SQUARE
    };
    [side(width), side(height)]
}

// ---- In the engine -----------------------------------------------------------------------------------------------------------------------------

static WAY: AtomicUsize = AtomicUsize::new(0);
static SIZE: AtomicUsize = AtomicUsize::new(0);
static ANEW: AtomicUsize = AtomicUsize::new(0);
static FRAME: AtomicUsize = AtomicUsize::new(0);
/// Where the engine has what it found of its device, and where a request for its pictures to be made anew.
static FOUND: AtomicUsize = AtomicUsize::new(0);
static REQUEST: AtomicUsize = AtomicUsize::new(0);

/// In place of the engine's function that chooses the way.
extern "system" fn chosen() -> u32 {
    // SAFETY: the function whose place this took.
    let engine: extern "system" fn() -> u32 = unsafe { std::mem::transmute(WAY.load(Acquire)) };
    // (It looks at its device the first time it runs.)
    let by_itself = engine();
    // SAFETY: a variable of the engine's.
    let found = unsafe { (FOUND.load(Relaxed) as *const u8).read_volatile() };
    let (able, ours) = (found & ABLE != 0, told().who != Who::Engine);
    let answer = way(by_itself, able, ours);
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    if LAST.swap(answer, Relaxed) != answer && ours {
        if answer == LIBRARYS_WAY {
            tracing::info!("the upscaler: the engine hands its picture over (it found {found:#x} of its device, and by itself would go way {by_itself})");
        } else {
            tracing::warn!("the upscaler: the engine goes way {answer} and hands nothing over: it found {found:#x} of its device, by itself would go way {by_itself}");
        }
    }
    answer
}

/// In place of the engine's function that says how large it draws for an output on the second way.
extern "system" fn size(of: usize, width: *mut i32, height: *mut i32, out_width: i32, out_height: i32) -> i32 {
    // SAFETY: the function whose place this took, with its own arguments.
    let engine: extern "system" fn(usize, *mut i32, *mut i32, i32, i32) -> i32 = unsafe { std::mem::transmute(SIZE.load(Acquire)) };
    let its = engine(of, width, height, out_width, out_height);
    let told = told();
    if told.who == Who::Engine {
        return its;
    }
    let [w, h] = drawn([out_width, out_height], told.part);
    // SAFETY: the two places the engine's function has just written.
    unsafe {
        width.write(w);
        height.write(h);
    }
    h
}

/// The engine makes its pictures anew, and is about to ask for the sizes.
extern "system" fn anew() {
    let now = possible();
    if TOLD.swap(now.word(), AcqRel) != now.word() {
        match now.who {
            Who::Engine => tracing::info!("the upscaler: the engine's own from here on"),
            who => tracing::info!("the upscaler: {} from here on, {:.3} of the output's width and height drawn", who.name(), now.part),
        }
    }
    crate::render::rr::anew("the engine makes its pictures anew");
    // SAFETY: the function whose place this took.
    let engine: extern "system" fn() = unsafe { std::mem::transmute(ANEW.load(Acquire)) };
    engine();
}

/// Whether the engine is to make its pictures anew: it was told something else than would be said now. (Not while much of the card's memory is in
/// pictures it gave up: there is not room for many sets of them.)
fn wants_anew(told: u64, now: Choice, given_up: u64) -> bool {
    told != NONE && told != now.word() && given_up < crate::settings::GIVEN_UP
}

/// The thread that draws begins a frame.
extern "system" fn frame(number: u64) -> u64 {
    if wants_anew(TOLD.load(Acquire), possible(), crate::render::pictures_given_up()) {
        // SAFETY: a variable of the engine's, a byte that its own code writes a one to and looks at on this thread. (With every frame until it was seen.)
        unsafe { (REQUEST.load(Relaxed) as *mut u8).write_volatile(1) };
    }
    crate::render::reflex::posted(number);
    // SAFETY: the function whose place this took, with its own argument.
    let engine: extern "system" fn(u64) -> u64 = unsafe { std::mem::transmute(FRAME.load(Acquire)) };
    engine(number)
}

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize, hooks: &'static Hooks) -> Result<(), String> {
    let mode = super::known(hooks.upscaler_mode, "the choice of the upscaler")?;
    let begins = super::known(hooks.post_frame_token, "the beginning of a frame")?;
    FOUND.store(base + mode.caps, Relaxed);
    REQUEST.store(base + mode.reset_request, Relaxed);
    // SAFETY: by contract; each of ours has the signature of the one it stands before.
    unsafe {
        super::before(base, &mode.pick, chosen as *const () as usize, &WAY, "the choice of the upscaler")?;
        super::before(base, &mode.render_size, size as *const () as usize, &SIZE, "the size that is drawn for the upscaler")?;
        super::before(base, &mode.reset_sizes, anew as *const () as usize, &ANEW, "the sizes of pictures made anew")?;
        super::before(base, &begins, frame as *const () as usize, &FRAME, "the beginning of a frame")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_consoles_library_is_only_chosen_for_one_of_ours() {
        // Nobody of ours: never, whatever the engine would choose.
        assert_eq!([7, 6, 2, 0].map(|engine| way(engine, true, false)), [6, 6, 2, 0]);
        // One of ours: on both consoles, but only instead of an upscaler, and only on a device that the engine finds fit.
        assert_eq!([7, 6, 2, 0].map(|engine| way(engine, true, true)), [7, 7, 2, 0]);
        assert_eq!([7, 6, 2].map(|engine| way(engine, false, true)), [6, 6, 2]);
    }

    #[test]
    fn what_is_drawn_is_whole_squares_or_everything() {
        let out = [3840, 2160];
        let parts = [1.0, 0.77, 2.0 / 3.0, 0.58, 0.5, 1.0 / 3.0].map(|p| drawn(out, p));
        assert_eq!(parts, [[3840, 2160], [2960, 1664], [2560, 1440], [2224, 1248], [1920, 1088], [1280, 720]]);
        // An output that is no whole number of squares: all of it is all of it, and a part of it never sticks out.
        assert_eq!([1.0, 0.999].map(|p| drawn([1366, 766], p)), [[1366, 766], [1360, 752]]);
        assert_eq!(drawn([20, 10], 0.5), [16, 16]);
    }

    #[test]
    fn a_choice_is_one_word() {
        let ours = Who::OURS.iter().flat_map(|&who| [1.0, 0.5].map(|part| Choice { who, part }));
        let all: Vec<_> = std::iter::once(ENGINES).chain(ours).collect();
        assert_eq!(all.iter().map(|c| Choice::of(c.word())).collect::<Vec<_>>(), all);
        assert!(all.iter().all(|c| c.word() != NONE));
        let mut words: Vec<_> = all.iter().map(|c| c.word()).collect();
        words.dedup();
        assert_eq!(words.len(), 7);
        assert_eq!([0, 1, 2, 3, 4].map(Who::of), [Some(Who::Engine), Some(Who::Dlss), Some(Who::Fsr), Some(Who::Xess), None]);
    }

    #[test]
    fn a_card_without_dlss_begins_with_fsr_if_that_is_there() {
        // As it was: DLSS where whoever starts the program has it, or the engine's own.
        for before in [Who::Engine, Who::Dlss] {
            assert_eq!([[true, false], [true, true], [false, false]].map(|card| usual(before, card)), [before; 3]);
            assert_eq!(usual(before, [false, true]), Who::Fsr);
        }
    }

    #[test]
    fn pictures_are_made_anew_for_a_change_and_not_too_often() {
        let (dlaa, half) = (Choice { who: Who::Dlss, part: 1.0 }, Choice { who: Who::Dlss, part: 0.5 });
        // (The engine has not asked yet: it will hear it when it does.)
        assert!(!wants_anew(NONE, dlaa, 0));
        assert!(!wants_anew(dlaa.word(), dlaa, 0));
        assert!(wants_anew(dlaa.word(), half, 0) && wants_anew(half.word(), ENGINES, 0) && wants_anew(ENGINES.word(), dlaa, 0));
        assert!(!wants_anew(dlaa.word(), half, u64::MAX));
        // Another of ours at the same size is a change too.
        assert!(wants_anew(dlaa.word(), Choice { who: Who::Fsr, ..dlaa }, 0));
    }
}
