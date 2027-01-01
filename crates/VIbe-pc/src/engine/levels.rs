//! What Native 2.0 mends in the engine's levels of quality, and two choices of its own: mirages, and how close together bounced light is gathered.
//!
//! What is wrong with these levels was first told by the notes that come with CNF (its `settings.md`); each place was then read in the game's
//! program, and the changes are written anew.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

use VIbe_game::hooks::Function;

static BASE: AtomicUsize = AtomicUsize::new(0);

macro_rules! engines {
    ($at:expr, $type:ty) => {
        std::mem::transmute::<usize, $type>($at.load(Acquire))
    };
}

// Mirages.

static MIRAGES: AtomicBool = AtomicBool::new(true);

pub(super) fn mirages(on: bool) {
    MIRAGES.store(on, Relaxed);
}

/// Under which angle to the eye hot ground mirrors: a value of the time of day's, which only the function below reads.
const MIRAGE: usize = 0xAB4_B7A4;
static ENGINES_GROUND: AtomicUsize = AtomicUsize::new(0);
static ENGINES_HAZE: AtomicUsize = AtomicUsize::new(0);

/// Hands the programs that wet the ground their numbers.
extern "system" fn ground(a: usize, b: usize, c: usize, d: usize) -> usize {
    // SAFETY: the engine's function with its own arguments; its own value, on the thread that reads it.
    unsafe {
        let at = (BASE.load(Relaxed) + MIRAGE) as *mut f32;
        let was = at.read();
        if !MIRAGES.load(Relaxed) {
            at.write(0.0);
        }
        let done = engines!(ENGINES_GROUND, extern "system" fn(usize, usize, usize, usize) -> usize)(a, b, c, d);
        at.write(was);
        done
    }
}

/// The shimmering air has four layers; the last lies over mirages alone. Where its numbers are that say how much there is of it: with these at
/// nought the engine itself says that a layer does nothing.
const LAST_LAYER: [usize; 4] = [0x128 + 0x10, 0x128 + 0x14, 0x128 + 0x20, 0x128 + 0x24];

extern "system" fn haze(layers: usize, b: usize, c: usize, d: usize) -> usize {
    // SAFETY: the engine's function with its own arguments; the layers are the caller's, and nobody else is at them.
    unsafe {
        let engine = engines!(ENGINES_HAZE, extern "system" fn(usize, usize, usize, usize) -> usize);
        if MIRAGES.load(Relaxed) {
            return engine(layers, b, c, d);
        }
        let was = LAST_LAYER.map(|at| ((layers + at) as *const f32).read());
        LAST_LAYER.iter().for_each(|at| ((layers + at) as *mut f32).write(0.0));
        let done = engine(layers, b, c, d);
        LAST_LAYER.iter().zip(was).for_each(|(at, was)| ((layers + at) as *mut f32).write(was));
        done
    }
}

// How close together bounced light is gathered.

/// How many pixels a square has on a side; 0: the quality's own.
static SQUARE: AtomicU32 = AtomicU32::new(0);

pub(super) fn square(pixels: Option<f64>) {
    SQUARE.store(pixels.map_or(0, |p| p as u32), Relaxed);
}

/// The qualities of the light: a row each, which begins with a square's side and how many places in it light is gathered at.
const QUALITIES: usize = 0x6B4_D760;
const ROW: usize = 0x100;
const ENGINES_OWN: [[u32; 2]; 4] = [[32, 2], [32, 4], [32, 4], [8, 1]];
/// The lists of rays keep a place's number in 16 bits.
const MOST: u64 = 0x1_0000;
/// The width and the height of what is drawn, of an object of the engine's.
const WIDTH: usize = 0x7B_4D80;
const HEIGHT: usize = 0x7B_4DC0;
static ENGINES_PLACES: AtomicUsize = AtomicUsize::new(0);

/// A quality's square and places for a picture of this size. Where there would be more than can be told apart, the squares are larger: the
/// engine's own finest quality has that at 3840x2160 too, where rays then belong to the wrong places.
fn places([own, each]: [u32; 2], wanted: u32, width: u32, height: u32) -> [u32; 2] {
    let (mut side, mut each) = match wanted {
        0 => (own, each),
        8 => (8, 1),
        // (The finest quality has one in each of its small squares; in larger ones it has what the one below it has.)
        side => (side, if own == 8 { 4 } else { each }),
    };
    let count = |side: u32, each: u32| u64::from(width.div_ceil(side)) * u64::from(height.div_ceil(side)) * u64::from(each);
    while side < 32 && count(side, each) > MOST {
        side *= 2;
    }
    // (At 7680x4320 even the largest squares are too many.)
    while count(side, each) > MOST && each > 1 {
        each /= 2;
    }
    [side, each]
}

/// Everything that bounced light is gathered with is made anew, for the size of `what`.
extern "system" fn gather(what: usize, b: usize, c: usize, d: usize) -> usize {
    let base = BASE.load(Relaxed);
    // SAFETY: the engine's functions with their own arguments, and its table, which this function is about to read on this thread.
    unsafe {
        let size = |at: usize| std::mem::transmute::<usize, extern "system" fn(usize) -> u32>(base + at)(what);
        let (width, height) = (size(WIDTH), size(HEIGHT));
        for (quality, own) in ENGINES_OWN.into_iter().enumerate() {
            ((base + QUALITIES + quality * ROW) as *mut [u32; 2]).write(places(own, SQUARE.load(Relaxed), width, height));
        }
        engines!(ENGINES_PLACES, extern "system" fn(usize, usize, usize, usize) -> usize)(what, b, c, d)
    }
}

// Menus over a game that stands still.

static FAST_MENUS: AtomicBool = AtomicBool::new(true);
static STANDS: AtomicBool = AtomicBool::new(false);

pub(super) fn fast_menus(on: bool) {
    FAST_MENUS.store(on, Relaxed);
}

/// Frames a second in such a menu.
pub(crate) const MENU_RATE: u32 = 120;

/// Whether the game stands still behind a menu that is to run at [`MENU_RATE`].
pub(crate) fn in_menu() -> bool {
    STANDS.load(Relaxed)
}

/// Two functions of the engine's that say so, for the thread that asks.
const STANDS_STILL: [usize; 2] = [0x4F8_62F0, 0x4F8_62D0];
/// How long a frame is meant to be, in microseconds. The clock takes no shorter steps than this.
const FRAME: usize = 0x98F_84AC;
const MENU_FRAME: u32 = 1_000_000 / MENU_RATE;
/// What the engine had there; 0: it has its own.
static FRAME_WAS: AtomicU32 = AtomicU32::new(0);
static ENGINES_LIMIT: AtomicUsize = AtomicUsize::new(0);

/// The frame's length now, and what to keep of the engine's: a menu shortens it, and what the engine has set meanwhile stays.
fn frame(now: u32, was: u32, menu: bool) -> (u32, u32) {
    match (menu, was) {
        (true, 0) if now > MENU_FRAME => (MENU_FRAME, now),
        (true, _) if was != 0 && now > MENU_FRAME => (MENU_FRAME, now),
        (false, was) if was != 0 => (if now == MENU_FRAME { was } else { now }, 0),
        _ => (now, was),
    }
}

/// Once a frame, before the engine waits for its turn.
extern "system" fn limit(a: usize, b: usize, c: usize, d: usize) -> usize {
    let base = BASE.load(Relaxed);
    // SAFETY: the engine's functions on a thread of its, and its number, which it reads here.
    unsafe {
        let stands = FAST_MENUS.load(Relaxed) && STANDS_STILL.iter().any(|at| std::mem::transmute::<usize, extern "system" fn() -> u8>(base + at)() != 0);
        let at = (base + FRAME) as *mut u32;
        let (now, was) = frame(at.read(), FRAME_WAS.load(Relaxed), stands);
        at.write(now);
        FRAME_WAS.store(was, Relaxed);
        STANDS.store(stands, Relaxed);
        glitters(base);
        engines!(ENGINES_LIMIT, extern "system" fn(usize, usize, usize, usize) -> usize)(a, b, c, d)
    }
}

// What the levels are made of.

/// In the settings as the function below gets them: each at its place in the block the player's go into, less [`PART`].
const PART: usize = 0x450;
const GLASS: usize = 0x4F4 - PART;
const MARKS: usize = 0x500 - PART;

/// How much farther marks of shots are made than the engine's table says: 1.5 from the third level on, which made the fourth the same.
static FARTHER: AtomicU32 = AtomicU32::new(0x3FC0_0000);
/// How small glass may be in the picture and still bend what is behind it, and the rest the engine has for that level.
static CLEAREST: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
/// The engine's for its finest level, and where it keeps which of them is in use.
const CLEAR: usize = 0x765_05E0;
const CLEAR_IN_USE: usize = 0x68B_6CF8;
/// By how much the sun's shadows are shifted on what they fall on, for four parts and once more.
const SHIFT: [usize; 5] = [0x84D_DBC0, 0x84D_DBC4, 0x84D_DBC8, 0x84D_DBCC, 0x84D_DBD0];

static ENGINES_LEVELS: AtomicUsize = AtomicUsize::new(0);

/// How far a level of glass goes: the engine's two sizes are parts of the picture's width.
fn clearest(engines: [u32; 4]) -> [u32; 4] {
    let mut ours = engines;
    for size in &mut ours[..2] {
        let was = f32::from_bits(*size);
        if (0.03..0.2).contains(&was) {
            *size = (was * 0.4).to_bits();
        }
    }
    ours
}

/// The longest step with which the air is marched through, of the row for the finest level. The engine has the third level's there.
const FOG_STEP: usize = 0x842_0D3C;
const FOG_STEP_HAS: f32 = 125.0;
const FOG_STEP_GETS: f32 = 75.0;

const LIGHTING: usize = 0x4B4 - PART;
/// Over which part of a lamp's reach glittering ground shows it: two numbers of the game's files, which only the function below reads.
const GLITTER: [usize; 2] = [0x6BA_7C94, 0x6BA_7C98];
static ALL_GLITTERS: AtomicBool = AtomicBool::new(false);
static GLITTER_WAS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// What a part is now, and which of the game's is kept meanwhile (0: none). At the finest level it is the whole reach.
fn glitter(now: f32, was: u32, all: bool) -> (f32, u32) {
    match (all, was) {
        (true, _) if now != 1.0 => (1.0, now.to_bits()),
        (false, was) if was != 0 => (if now == 1.0 { f32::from_bits(was) } else { now }, 0),
        _ => (now, was),
    }
}

/// Once a frame.
///
/// # Safety
/// The program of this build is mapped at `base`.
unsafe fn glitters(base: usize) {
    for (at, kept) in GLITTER.iter().zip(&GLITTER_WAS) {
        let at = (base + at) as *mut f32;
        // SAFETY: by contract; aligned numbers of the engine's, which it only writes when it reads its files.
        unsafe {
            let (now, was) = glitter(at.read(), kept.load(Relaxed), ALL_GLITTERS.load(Relaxed));
            kept.store(was, Relaxed);
            at.write(now);
        }
    }
}

/// The settings go to all parts of the engine.
extern "system" fn levels(settings: usize, all: usize, c: usize, d: usize) -> usize {
    let base = BASE.load(Relaxed);
    // SAFETY: the engine's function with its own arguments; then its own numbers, on the thread that has just written them.
    unsafe {
        let level = |at: usize| ((settings + at) as *const i32).read();
        ALL_GLITTERS.store(level(LIGHTING) >= 3, Relaxed);
        FARTHER.store(if level(MARKS) >= 3 { 3f32 } else { 1.5 }.to_bits(), Relaxed);
        let done = engines!(ENGINES_LEVELS, extern "system" fn(usize, usize, usize, usize) -> usize)(settings, all, c, d);
        // (At the start the engine sets this to 1 after its settings, and that is what its pictures were made with. Any later change of a setting
        // worked it out from the shadows' size.)
        SHIFT.iter().for_each(|at| ((base + at) as *mut f32).write(1.0));
        let step = (base + FOG_STEP) as *mut f32;
        if step.read() == FOG_STEP_HAS {
            step.write(FOG_STEP_GETS);
        }
        if level(GLASS) >= 3 {
            let ours = clearest(((base + CLEAR) as *const [u32; 4]).read());
            CLEAREST.iter().zip(ours).for_each(|(to, n)| to.store(n, Relaxed));
            ((base + CLEAR_IN_USE) as *mut usize).write(CLEAREST.as_ptr() as usize);
        }
        done
    }
}

/// `mulss xmm1, 1.5` for marks from the third level on. The stub does it with [`FARTHER`].
const MARKS_AT: usize = 0x177_63B5;
const MARKS_HAS: [u8; 8] = [0xC5, 0xF2, 0x59, 0x0D, 0x03, 0x39, 0x9E, 0x04];

fn marks_stub(farther: usize) -> Vec<u8> {
    let mut code = vec![0x50, 0x48, 0xB8]; // push rax; mov rax, farther
    code.extend((farther as u64).to_le_bytes());
    code.extend([0xC5, 0xF2, 0x59, 0x08, 0x58, 0xC3]); // vmulss xmm1, xmm1, [rax]; pop rax; ret
    code
}

/// The size of the map of see-through shadows: the sun's, halved as often as a function says for the level. That is once for the fourth level,
/// less than the third has. The stub gives the fourth twice the sun's, 4096 at most.
const THROUGH_AT: usize = 0xCC_3B96;
const THROUGH_HAS: [u8; 12] = [0xE8, 0xC5, 0xBA, 0x5C, 0x02, 0xC4, 0xE2, 0x7A, 0xF7, 0x5C, 0x24, 0x5C];
const THROUGH_STUB: &[u8] = &[
    0x8B, 0x5C, 0x24, 0x64, // mov ebx, [rsp+0x64] (0x5c, and where this returns to)
    0x83, 0xF9, 0x03, // cmp ecx, 3
    0x75, 0x10, // jne lower
    0x01, 0xDB, // add ebx, ebx
    0x81, 0xFB, 0x00, 0x10, 0x00, 0x00, // cmp ebx, 4096
    0x76, 0x05, // jbe done
    0xBB, 0x00, 0x10, 0x00, 0x00, // mov ebx, 4096
    0xC3, // done: ret
    // lower: as the engine's function has it: 2 for level 0, none for 2, else 1
    0x31, 0xC0, // xor eax, eax
    0x83, 0xF9, 0x02, // cmp ecx, 2
    0x0F, 0x95, 0xC0, // setne al
    0x85, 0xC9, // test ecx, ecx
    0x75, 0x02, // jne shift
    0xB0, 0x02, // mov al, 2
    0x89, 0xC1, // shift: mov ecx, eax
    0xD3, 0xFB, // sar ebx, cl
    0xC3, // ret
];

/// Up to which part of the distance mirrors have whole trees, for the first two levels.
const MIRRORED: usize = 0x620_34A8;
/// How much farther out a tree's flat picture begins, for the last two levels: 1.5 and 2. The whole tree ends where it did, and between the two there was none.
const PICTURES: usize = 0x620_34C0;

fn bytes(numbers: &[f32]) -> Vec<u8> {
    numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    BASE.store(base, Relaxed);
    let at = |rva, entry| Function { rva, entry, rip_relative: &[] };
    const MANY: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
    const GROUND: &[u8] = &[0x56, 0x57, 0x48, 0x81, 0xEC, 0x88, 0x01, 0, 0];
    const LEVELS: &[u8] = &[0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x38];
    for (quality, own) in ENGINES_OWN.iter().enumerate() {
        // SAFETY: by contract the program is mapped, and this is its table.
        let has = unsafe { ((base + QUALITIES + quality * ROW) as *const [u32; 2]).read() };
        if has != *own {
            return Err(format!("the engine: quality {quality} of bounced light has other squares: {has:?}"));
        }
    }
    // SAFETY: by contract; the signatures are read in the engine's code, and every byte that changes is compared.
    unsafe {
        super::change(base, MIRRORED, &bytes(&[0.075; 2]), &bytes(&[0.15; 2]), "trees in mirrors")?;
        super::change(base, PICTURES, &bytes(&[1.5, 2.0]), &bytes(&[1.0; 2]), "where the pictures of trees begin")?;
        let stub = |at: usize, has: &[u8], stub: &[u8], what: &str| VIbe_loader::call_stub(base + at, has, stub).map_err(|e| format!("the engine: {what} at +{at:#x}: {e}"));
        stub(MARKS_AT, &MARKS_HAS, &marks_stub(FARTHER.as_ptr() as usize), "how far marks are made")?;
        stub(THROUGH_AT, &THROUGH_HAS, THROUGH_STUB, "the size of see-through shadows")?;
        super::before(base, &at(0xA9_D0F0, GROUND), ground as *const () as usize, &ENGINES_GROUND, "the wet ground")?;
        super::before(base, &at(0x28E_DF70, MANY), haze as *const () as usize, &ENGINES_HAZE, "the layers of shimmering air")?;
        super::before(base, &at(0x1EE_7BC0, MANY), gather as *const () as usize, &ENGINES_PLACES, "where bounced light is gathered")?;
        super::before(base, &at(0x12_0530, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40]), limit as *const () as usize, &ENGINES_LIMIT, "the frame's turn")?;
        super::before(base, &at(0x224_34A0, LEVELS), levels as *const () as usize, &ENGINES_LEVELS, "the levels of quality")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_never_more_places_than_their_numbers_can_tell() {
        let count = |[side, each]: [u32; 2], w: u32, h: u32| u64::from(w.div_ceil(side)) * u64::from(h.div_ceil(side)) * u64::from(each);
        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160), (5120, 2160), (7680, 4320)] {
            for own in ENGINES_OWN {
                for wanted in [0, 8, 16, 32] {
                    let got = places(own, wanted, w, h);
                    assert!(count(got, w, h) <= MOST, "{w}x{h} {own:?} {wanted}: {got:?}");
                    assert!([8, 16, 32].contains(&got[0]) && (1..=4).contains(&got[1]));
                }
            }
        }
        // Without a choice the engine's own stay wherever they can.
        for own in ENGINES_OWN {
            assert_eq!(places(own, 0, 2560, 1440), own);
        }
        assert_eq!(places([32, 4], 16, 2560, 1440), [16, 4]);
        assert_eq!(places([32, 4], 8, 2560, 1440), [8, 1]);
        assert_eq!(places([8, 1], 0, 3840, 2160), [16, 1]);
        assert_eq!(places([32, 4], 16, 3840, 2160), [32, 4]);
    }

    #[test]
    fn a_menu_is_faster_and_the_game_has_its_own_rate_again() {
        let (now, was) = frame(16_666, 0, true);
        assert_eq!((now, was), (8_333, 16_666));
        assert_eq!(frame(now, was, true), (8_333, 16_666));
        assert_eq!(frame(now, was, false), (16_666, 0));
        // Another rate chosen in the menu counts from then on.
        assert_eq!(frame(33_333, was, true), (8_333, 33_333));
        assert_eq!(frame(33_333, was, false), (33_333, 0));
        // What is as fast already stays.
        assert_eq!(frame(8_333, 0, true), (8_333, 0));
        assert_eq!(frame(4_166, 0, true), (4_166, 0));
        assert_eq!(frame(16_666, 0, false), (16_666, 0));
    }

    #[test]
    fn lamps_glitter_over_their_whole_reach_only_at_the_finest_level() {
        let had = 0.4f32;
        assert_eq!(glitter(had, 0, false), (had, 0));
        assert_eq!(glitter(had, 0, true), (1.0, had.to_bits()));
        assert_eq!(glitter(1.0, had.to_bits(), true), (1.0, had.to_bits()));
        assert_eq!(glitter(1.0, had.to_bits(), false), (had, 0));
        // The game's files were read again meanwhile.
        assert_eq!(glitter(0.5, had.to_bits(), true), (1.0, 0.5f32.to_bits()));
        assert_eq!(glitter(0.5, had.to_bits(), false), (0.5, 0));
    }

    #[test]
    fn glass_may_be_smaller_and_the_rest_of_its_level_stays() {
        let engines = [0.05f32.to_bits(), 0.05f32.to_bits(), 0x0101, 7];
        let ours = clearest(engines);
        assert!((f32::from_bits(ours[0]) - 0.02).abs() < 1e-6 && ours[2..] == engines[2..]);
        // (Other numbers than expected stay.)
        assert_eq!(clearest([0, 0x3F80_0000, 1, 2]), [0, 0x3F80_0000, 1, 2]);
    }

    /// Runs a stub as the engine's code would.
    fn placed(code: &[u8]) -> usize {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of this test's own.
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as *mut u8;
            assert!(!page.is_null());
            std::ptr::copy_nonoverlapping(code.as_ptr(), page, code.len());
            page as usize
        }
    }

    #[test]
    fn see_through_shadows_are_finest_at_the_finest_level() {
        // push rbx; sub rsp, 0x60; mov [rsp+0x5c], edx; mov rax, stub; call rax; mov eax, ebx; add rsp, 0x60; pop rbx; ret
        let mut code = vec![0x53, 0x48, 0x83, 0xEC, 0x60, 0x89, 0x54, 0x24, 0x5C, 0x48, 0xB8];
        code.extend((placed(THROUGH_STUB) as u64).to_le_bytes());
        code.extend([0xFF, 0xD0, 0x89, 0xD8, 0x48, 0x83, 0xC4, 0x60, 0x5B, 0xC3]);
        // SAFETY: the code above, with its two arguments.
        let size = unsafe { std::mem::transmute::<usize, extern "system" fn(i32, i32) -> i32>(placed(&code)) };
        assert_eq!([0, 1, 2, 3].map(|level| size(level, 2048)), [512, 1024, 2048, 4096]);
        assert_eq!([size(3, 1280), size(3, 4096)], [2560, 4096]);
    }

    #[test]
    fn marks_go_as_far_as_the_number_says() {
        static TIMES: AtomicU32 = AtomicU32::new(0);
        TIMES.store(3f32.to_bits(), Relaxed);
        // vmovaps xmm1, xmm0; mov rax, stub; call rax; vmovaps xmm0, xmm1; ret
        let mut code = vec![0x48, 0x83, 0xEC, 0x28, 0xC5, 0xF8, 0x28, 0xC8, 0x48, 0xB8];
        code.extend((placed(&marks_stub(TIMES.as_ptr() as usize)) as u64).to_le_bytes());
        code.extend([0xFF, 0xD0, 0xC5, 0xF8, 0x28, 0xC1, 0x48, 0x83, 0xC4, 0x28, 0xC3]);
        // SAFETY: as above.
        let far = unsafe { std::mem::transmute::<usize, extern "system" fn(f32) -> f32>(placed(&code)) };
        assert_eq!(far(20.0), 60.0);
    }
}
