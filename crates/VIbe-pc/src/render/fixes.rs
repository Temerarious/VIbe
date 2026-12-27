//! Fixes that can be left out one by one, to see in the game what each of them does (`VIbe_FIX_VIEWS`, `VIbe_FIX_LISTS`, `VIbe_FIX_CUTS`,
//! `VIbe_FIX_MEMORY`; `0`: it is left out). `swap` for the lists or the cuts has that one on and off in turn, and the log says how long the frames were with it
//! and without.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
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
}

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
        let ways = Ways { views: of("VIbe_FIX_VIEWS", false), lists: of("VIbe_FIX_LISTS", true), cuts: of("VIbe_FIX_CUTS", true), memory: of("VIbe_FIX_MEMORY", false) };
        tracing::info!("fixes: a slot that borrows {:?}, a list's split {:?}, a list's other ends {:?}, the dealing of memory {:?}", ways.views, ways.lists, ways.cuts, ways.memory);
        ways
    })
}

/// Whether a slot that borrows a view lets its own go while nobody else makes it.
pub(super) fn views() -> bool {
    ways().views == Way::On
}

/// Which turn it is, if they are taken.
static NOW_OFF: AtomicBool = AtomicBool::new(false);

fn now(way: Way) -> bool {
    match way {
        Way::On => true,
        Way::Off => false,
        Way::Swap => !NOW_OFF.load(Relaxed),
    }
}

/// Whether our list goes on where the engine only begins another one for the same segment.
pub(super) fn lists() -> bool {
    now(ways().lists)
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
    now(ways().cuts)
}

/// Whether memory comes from the fullest small heap that has room ([`super::dealing`]).
pub(super) fn memory() -> bool {
    ways().memory == Way::On
}

/// Splits met with a list of ours open: those it went on over, and those it ended at.
static SPLITS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(super) fn split(goes_on: bool) {
    SPLITS[usize::from(!goes_on)].fetch_add(1, Relaxed);
}

struct Turns {
    frames: u32,
    since: Option<Instant>,
    /// With and without: so many frames, and how long they took.
    sums: [(u32, Duration); 2],
}

impl Turns {
    const NEW: Turns = Turns { frames: 0, since: None, sums: [(0, Duration::ZERO); 2] };

    /// A frame of the turn `off` is over: how long the counted frames of it took, each, if it was the last one.
    fn frame(&mut self, off: bool, now: Instant) -> Option<f64> {
        self.frames += 1;
        if self.frames == SETTLING {
            self.since = Some(now);
        }
        if self.frames < TURN {
            return None;
        }
        let took = now - self.since.take()?;
        self.frames = 0;
        let sum = &mut self.sums[usize::from(off)];
        *sum = (sum.0 + TURN - SETTLING, sum.1 + took);
        Some(took.as_secs_f64() * 1e3 / f64::from(TURN - SETTLING))
    }

    fn mean(&self, off: bool) -> f64 {
        let (frames, took) = self.sums[usize::from(off)];
        if frames == 0 { 0.0 } else { took.as_secs_f64() * 1e3 / f64::from(frames) }
    }
}

/// The engine's frame is over.
pub(super) fn frame() {
    static TURNS: Mutex<Turns> = Mutex::new(Turns::NEW);
    let of_cuts = ways().cuts == Way::Swap;
    let swaps = of_cuts || ways().lists == Way::Swap;
    let off = if of_cuts { !cuts() } else { !lists() };
    let mut turns = TURNS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(each) = turns.frame(off, Instant::now()) else { return };
    let [on, ended] = SPLITS.each_ref().map(|n| n.load(Relaxed));
    tracing::info!(
        "fixes: {} the {} fix {each:.2} ms a frame; so far {:.2} with it, {:.2} without; splits: {on} gone over, {ended} ended at",
        if off { "without" } else { "with" },
        if of_cuts { "cuts" } else { "list" },
        turns.mean(false),
        turns.mean(true)
    );
    if swaps {
        NOW_OFF.store(!off, Relaxed);
    }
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
    fn a_turns_first_frames_do_not_count() {
        let (mut turns, start) = (Turns::NEW, Instant::now());
        let ms = |n: u64| start + Duration::from_millis(n);
        // 30 slow frames, then 270 of 10 ms; the next turn's take 20.
        for n in 1..TURN {
            assert_eq!(turns.frame(false, ms(if n <= SETTLING { 100 * u64::from(n) } else { 3000 + 10 * u64::from(n - SETTLING) })), None);
        }
        assert_eq!(turns.frame(false, ms(5700)), Some(10.0));
        for n in 1..TURN {
            assert_eq!(turns.frame(true, ms(5700 + 20 * u64::from(n))), None);
        }
        assert_eq!(turns.frame(true, ms(5700 + 6000)), Some(20.0));
        assert_eq!((turns.mean(false), turns.mean(true)), (10.0, 20.0));
    }
}
