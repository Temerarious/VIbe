//! Fixes that can be left out one by one, to see in the game what each of them does (`VIbe_FIX_VIEWS`, `VIbe_FIX_LISTS`, `VIbe_FIX_CUTS`,
//! `VIbe_FIX_MEMORY`, `VIbe_FIX_TIGHT`, `VIbe_FIX_BOUNDS`, `VIbe_FIX_COUNTS`, `VIbe_FIX_ENDS`; `0`: it is left out). `swap` for the lists, the
//! cuts, the tight programs or the particles' bounds has that one on and off in turn, and the log says how long the frames were with it and without. Of several that swap
//! each next one does so half as often, so that every one meets all the others on and off.
//! `VIbe_FIX_FRAMES` is no fix: with `swap` frames are generated in some turns only, to see what that costs the engine's own (`0`: none are).
#[cfg(test)]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Frames in a turn, and how many of its first do not count.
const TURN: u32 = 300;
const SETTLING: u32 = 30;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    On,
    Off,
    Swap,
}

struct Ways {
    views: Way,
    lists: Way,
    cuts: Way,
    memory: Way,
    tight: Way,
    bounds: Way,
    counts: Way,
    ends: Way,
    frames: Way,
}

/// Those that can swap, and what the log calls them.
const LISTS: usize = 0;
const CUTS: usize = 1;
const TIGHT: usize = 2;
const BOUNDS: usize = 3;
const FRAMES: usize = 4;
const NAMES: [&str; 5] = ["the list fix", "the cuts fix", "tight programs", "the particles' bounds with the card", "generated frames"];

fn way(said: Option<&str>, swaps: bool) -> Way {
    match said.map(str::trim) {
        Some("0") => Way::Off,
        Some("swap") if swaps => Way::Swap,
        _ => Way::On,
    }
}

fn ways() -> &'static Ways {
    static WAYS: OnceLock<Ways> = OnceLock::new();
    WAYS.get_or_init(|| {
        let of = |name: &str, swaps| way(std::env::var(name).ok().as_deref(), swaps);
        let ways = Ways { views: of("VIbe_FIX_VIEWS", false), lists: of("VIbe_FIX_LISTS", true), cuts: of("VIbe_FIX_CUTS", true), memory: of("VIbe_FIX_MEMORY", false), tight: of("VIbe_FIX_TIGHT", true), bounds: of("VIbe_FIX_BOUNDS", true), counts: of("VIbe_FIX_COUNTS", false), ends: of("VIbe_FIX_ENDS", false), frames: of("VIbe_FIX_FRAMES", true) };
        tracing::info!("fixes: a slot that borrows {:?}, a list's split {:?}, a list's other ends {:?}, the dealing of memory {:?}", ways.views, ways.lists, ways.cuts, ways.memory);
        tracing::info!("fixes: tight programs {:?}, the particles' bounds with the card {:?}, the wait for emptied counts {:?}, noughts behind constants {:?}", ways.tight, ways.bounds, ways.counts, ways.ends);
        tracing::info!("fixes: generated frames {:?}", ways.frames);
        ways
    })
}

/// Whether a slot that borrows a view lets its own go while nobody else makes it.
pub(super) fn views() -> bool {
    ways().views == Way::On
}

/// Which of those that swap are off in this turn, a bit each.
static NOW_OFF: AtomicU32 = AtomicU32::new(0);

fn now(way: Way, which: usize) -> bool {
    match way {
        Way::On => true,
        Way::Off => false,
        Way::Swap => NOW_OFF.load(Relaxed) >> which & 1 == 0,
    }
}

/// Whether our list goes on where the engine only begins another one for the same segment.
pub(super) fn lists() -> bool {
    now(ways().lists, LISTS)
}

/// Set by a test that has lists end where the engine ends them.
#[cfg(test)]
pub(super) static AS_THE_ENGINE: AtomicBool = AtomicBool::new(false);

/// Whether the engine's own list goes on there, and behind a word nobody waits for ([`super::cuts`]).
pub(super) fn cuts() -> bool {
    #[cfg(test)]
    if AS_THE_ENGINE.load(Relaxed) {
        return false;
    }
    now(ways().cuts, CUTS)
}

/// Whether memory comes from the fullest small heap that has room ([`super::dealing`]).
pub(super) fn memory() -> bool {
    ways().memory == Way::On
}

/// Whether pipelines that are there in both forms are set in the tight one ([`super::pack::Pack::tight`]).
pub(super) fn tight() -> bool {
    now(ways().tight, TIGHT)
}

/// Whether any pipeline is made in that form, and whether those have the usual one beside it.
pub(super) fn tight_at_all() -> bool {
    ways().tight != Way::Off
}

pub(super) fn tight_in_turn() -> bool {
    ways().tight == Way::Swap
}

/// Whether the card works out the particles' bounds in memory of its own ([`super::recorder`]).
pub(super) fn bounds() -> bool {
    now(ways().bounds, BOUNDS)
}

/// Whether the picture's brightness is counted only when the counts are empty.
pub(super) fn counts() -> bool {
    ways().counts == Way::On
}

/// Whether a program that reads past the end of its constants finds nought there.
pub(super) fn ends() -> bool {
    ways().ends == Way::On
}

/// Whether frames are generated, if the player wants them.
pub(super) fn frames() -> bool {
    now(ways().frames, FRAMES)
}

/// Which are off in a turn: of those that swap the first in every other one, the next in every other two, and so on.
fn off_in(turn: u32, swap: &[usize]) -> u32 {
    swap.iter().enumerate().map(|(k, which)| (turn >> k & 1) << which).sum()
}

/// Splits met with a list of ours open: those it went on over, and those it ended at.
static SPLITS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(super) fn split(goes_on: bool) {
    SPLITS[usize::from(!goes_on)].fetch_add(1, Relaxed);
}

struct Turns {
    frames: u32,
    since: Option<Instant>,
    /// Turns so far.
    turn: u32,
    /// Of each that can swap, with and without: so many frames, and how long they took.
    sums: [[(u32, Duration); 2]; NAMES.len()],
}

impl Turns {
    const NEW: Turns = Turns { frames: 0, since: None, turn: 0, sums: [[(0, Duration::ZERO); 2]; NAMES.len()] };

    /// A frame of a turn without those in `off` is over: how long the counted frames of it took, each, if it was the last one.
    fn frame(&mut self, off: u32, now: Instant) -> Option<f64> {
        self.frames += 1;
        if self.frames == SETTLING {
            self.since = Some(now);
        }
        if self.frames < TURN {
            return None;
        }
        let took = now - self.since.take()?;
        self.frames = 0;
        self.turn += 1;
        for (which, sums) in self.sums.iter_mut().enumerate() {
            let sum = &mut sums[(off >> which & 1) as usize];
            *sum = (sum.0 + TURN - SETTLING, sum.1 + took);
        }
        Some(took.as_secs_f64() * 1e3 / f64::from(TURN - SETTLING))
    }

    fn mean(&self, which: usize, off: bool) -> f64 {
        let (frames, took) = self.sums[which][usize::from(off)];
        if frames == 0 { 0.0 } else { took.as_secs_f64() * 1e3 / f64::from(frames) }
    }
}

/// The engine's frame is over.
pub(super) fn frame() {
    static TURNS: Mutex<Turns> = Mutex::new(Turns::NEW);
    let w = ways();
    let swap: Vec<usize> = [w.lists, w.cuts, w.tight, w.bounds, w.frames].iter().enumerate().filter(|(_, way)| **way == Way::Swap).map(|(which, _)| which).collect();
    let off = NOW_OFF.load(Relaxed);
    let mut turns = TURNS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(each) = turns.frame(off, Instant::now()) else { return };
    let [on, ended] = SPLITS.each_ref().map(|n| n.load(Relaxed));
    let so_far: String = swap
        .iter()
        .map(|&n| format!("; {} {}, so far {:.2} with and {:.2} without", NAMES[n], if off >> n & 1 == 0 { "on" } else { "off" }, turns.mean(n, false), turns.mean(n, true)))
        .collect();
    tracing::info!("fixes: {each:.2} ms a frame{so_far}; splits: {on} gone over, {ended} ended at");
    NOW_OFF.store(off_in(turns.turn, &swap), Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fix_is_on_unless_somebody_leaves_it_out() {
        assert_eq!([None, Some(""), Some("1"), Some(" 0 "), Some("swap")].map(|s| way(s, false)), [Way::On, Way::On, Way::On, Way::Off, Way::On]);
        assert_eq!(way(Some("swap"), true), Way::Swap);
    }

    #[test]
    fn each_that_swaps_meets_the_others_on_and_off() {
        assert_eq!([0, 1, 2, 3, 4].map(|n| off_in(n, &[TIGHT, BOUNDS])), [0, 1 << TIGHT, 1 << BOUNDS, 1 << TIGHT | 1 << BOUNDS, 0]);
        assert_eq!([0, 1, 2].map(|n| (off_in(n, &[CUTS]), off_in(n, &[]))), [(0, 0), (1 << CUTS, 0), (0, 0)]);
    }

    #[test]
    fn a_turns_first_frames_do_not_count() {
        let (mut turns, start) = (Turns::NEW, Instant::now());
        let ms = |n: u64| start + Duration::from_millis(n);
        // 30 slow frames, then 270 of 10 ms; the next turn's take 20.
        for n in 1..TURN {
            assert_eq!(turns.frame(0, ms(if n <= SETTLING { 100 * u64::from(n) } else { 3000 + 10 * u64::from(n - SETTLING) })), None);
        }
        assert_eq!(turns.frame(0, ms(5700)), Some(10.0));
        for n in 1..TURN {
            assert_eq!(turns.frame(1 << TIGHT, ms(5700 + 20 * u64::from(n))), None);
        }
        assert_eq!(turns.frame(1 << TIGHT, ms(5700 + 6000)), Some(20.0));
        assert_eq!((turns.mean(TIGHT, false), turns.mean(TIGHT, true)), (10.0, 20.0));
        // Everything else was on all the time.
        assert_eq!((turns.mean(BOUNDS, false), turns.mean(BOUNDS, true), turns.turn), (15.0, 0.0, 2));
    }
}
