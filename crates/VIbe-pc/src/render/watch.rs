//! For a test (`VIbe_PC_RENDER_WATCH=1`): slots that go on showing one texture of the files while another is on its way to them, and for how long.
//!
//! A slot whose texture is on its way shows what it did before (`Views::see`). As a rule that is the same picture with fewer levels. Where it is
//! another picture, something wears it for some frames. Here each such time is written down, and with F11 the player says "now": then the log gets the
//! last of them, the files' textures that lack levels the engine wants, and the textures the engine draws into. F6 stops the moving of textures between
//! heaps and the use of one nobody has any more as the next of its kind, and lets both go on again.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

const F6: i32 = 0x75;
const F11: i32 = 0x7A;
/// How far back the player's "now" looks, how many are kept for that, and how many the log has whole without being asked.
const BACK: Duration = Duration::from_secs(10);
const KEPT: usize = 4096;
const SAID: u64 = 400;
/// One that shows another's for so long is said while it still does.
const LONG: Duration = Duration::from_millis(500);

pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_PC_RENDER_WATCH").is_some_and(|v| v == "1"))
}

static STILL: AtomicBool = AtomicBool::new(false);

/// Textures stay where they are, and none is used again.
pub(super) fn still() -> bool {
    STILL.load(Relaxed)
}

/// What picture a texture is, whatever its levels, and its description in short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Who {
    /// Where it is from ("file", "loaded", "memory", "drawn"), and which one there.
    pub(crate) from: &'static str,
    pub(crate) id: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) mips: u32,
    pub(crate) format: u32,
}

impl std::fmt::Display for Who {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {:#x} {}x{} mips {} format {}", self.from, self.id, self.width, self.height, self.mips, self.format)
    }
}

/// A slot shows `old` and is to show `new`.
struct Wait {
    turn: u32,
    since: Instant,
    old: Who,
    new: Who,
    said: bool,
}

struct Event {
    at: Instant,
    slot: u32,
    lasted: Duration,
    old: Who,
    new: Who,
}

#[derive(Default)]
struct Books {
    /// What each slot shows, and what it was told to show last.
    shows: HashMap<u32, Who>,
    wanted: HashMap<u32, Who>,
    waits: HashMap<u32, Wait>,
    recent: VecDeque<Event>,
    events: u64,
    longest: Duration,
    over_a_frame: u64,
    frames: u64,
    down: [bool; 2],
}

impl Books {
    /// The slot was told to show `new`, and that is on its way (`coming`) while it shows something of ours (`drawn`) or of the files (`None`), or not.
    fn told(&mut self, slot: u32, turn: u32, new: Who, coming: bool, drawn: Option<Who>, now: Instant) {
        self.wanted.insert(slot, new);
        self.waits.remove(&slot);
        if coming
            && let Some(old) = drawn.or_else(|| self.shows.get(&slot).copied())
            && old != new
        {
            self.waits.insert(slot, Wait { turn, since: now, old, new, said: false });
        }
    }

    /// The slot shows what it was told to. How long it showed another picture.
    fn came(&mut self, slot: u32, now: Instant) -> Option<&Event> {
        if let Some(&who) = self.wanted.get(&slot) {
            self.shows.insert(slot, who);
        }
        let w = self.waits.remove(&slot)?;
        let lasted = now.saturating_duration_since(w.since);
        self.events += 1;
        self.longest = self.longest.max(lasted);
        self.over_a_frame += u64::from(lasted >= Duration::from_millis(16));
        if self.recent.len() >= KEPT {
            self.recent.pop_front();
        }
        self.recent.push_back(Event { at: now, slot, lasted, old: w.old, new: w.new });
        self.recent.back()
    }
}

fn books() -> MutexGuard<'static, Books> {
    static BOOKS: OnceLock<Mutex<Books>> = OnceLock::new();
    BOOKS.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn told(slot: u32, turn: u32, new: Who, coming: bool, drawn: Option<Who>) {
    books().told(slot, turn, new, coming, drawn, Instant::now());
}

/// (Every time something comes to a slot.)
pub(super) fn came(slot: u32) {
    let mut b = books();
    let n = b.events;
    if let Some(e) = b.came(slot, Instant::now())
        && n < SAID
    {
        tracing::info!("watch: slot {slot} showed another picture for {:.1} ms: {} in place of {}", e.lasted.as_secs_f64() * 1e3, e.old, e.new);
    }
}

/// The slot shows nothing now.
pub(super) fn emptied(slot: u32) {
    let mut b = books();
    b.shows.remove(&slot);
    b.waits.remove(&slot);
}

/// Once a frame. `there`: the slot is still in that turn; `more`: what else the log is to have when the player says "now".
pub(super) fn frame(there: impl Fn(u32, u32) -> bool, more: impl FnOnce() -> Vec<String>) {
    let now = Instant::now();
    // SAFETY: a plain query of Windows'.
    let down = [F6, F11].map(|key| unsafe { GetAsyncKeyState(key) } < 0);
    let mut b = books();
    let pressed = [0, 1].map(|n| down[n] && !b.down[n]);
    b.down = down;
    b.frames += 1;
    if b.frames.is_multiple_of(30) {
        b.waits.retain(|&slot, w| there(slot, w.turn));
        for (slot, w) in b.waits.iter_mut().filter(|(_, w)| !w.said && now.saturating_duration_since(w.since) >= LONG) {
            w.said = true;
            tracing::info!("watch: slot {slot} still shows another picture after {} ms: {} in place of {}", w.since.elapsed().as_millis(), w.old, w.new);
        }
    }
    if b.frames.is_multiple_of(300) {
        tracing::info!("{}", line(&b));
    }
    if pressed[0] {
        let still = !STILL.fetch_xor(true, Relaxed);
        tracing::info!("watch: F6: textures {}", if still { "stay where they are, none is used again" } else { "move and are used again" });
    }
    if pressed[1] {
        tracing::info!("watch: F11, the player sees it now. {}", line(&b));
        for e in b.recent.iter().rev().take_while(|e| now.saturating_duration_since(e.at) <= BACK).take(200) {
            let (ago, lasted) = (now.saturating_duration_since(e.at).as_secs_f64(), e.lasted.as_secs_f64() * 1e3);
            tracing::info!("watch: {ago:.2} s ago, slot {}, {lasted:.1} ms: {} in place of {}", e.slot, e.old, e.new);
        }
        drop(b);
        more().into_iter().for_each(|l| tracing::info!("watch: {l}"));
    }
}

fn line(b: &Books) -> String {
    format!(
        "watch: {} times a slot showed another picture while its own was on its way ({} of them for 16 ms or more, the longest {:.1} ms), {} do now; textures {}",
        b.events,
        b.over_a_frame,
        b.longest.as_secs_f64() * 1e3,
        b.waits.len(),
        if still() { "stay where they are" } else { "move" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(id: u64) -> Who {
        Who { from: "file", id, width: 512, height: 512, mips: 10, format: 98 }
    }

    #[test]
    fn only_another_picture_counts_and_for_as_long_as_it_is_there() {
        let (mut b, t) = (Books::default(), Instant::now());
        let after = |ms| t + Duration::from_millis(ms);
        // Nothing was there before.
        b.told(5, 1, who(1), true, None, t);
        assert!(b.came(5, after(9)).is_none());
        // The same picture with other levels.
        b.told(5, 2, who(1), true, None, after(10));
        assert!(b.came(5, after(20)).is_none());
        // Another, on its way for 30 ms; and one that is there at once.
        b.told(5, 3, who(2), true, None, after(30));
        let e = b.came(5, after(60)).unwrap();
        assert_eq!((e.old, e.new, e.lasted), (who(1), who(2), Duration::from_millis(30)));
        b.told(5, 4, who(3), false, None, after(70));
        assert!(b.came(5, after(70)).is_none());
        assert_eq!((b.shows[&5], b.events, b.over_a_frame), (who(3), 1, 1));
        // In place of one the engine draws.
        let drawn = Who { from: "drawn", ..who(9) };
        b.told(6, 1, who(4), true, Some(drawn), t);
        assert_eq!(b.came(6, after(2)).map(|e| e.old), Some(drawn));
    }
}
