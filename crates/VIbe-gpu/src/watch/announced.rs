//! What the title says it wrote, set beside what the write watch and the
//! guards find written (`VIbe_LOCK_HOOKS=1`; counting only, nothing is
//! copied by it).
//!
//! The title writes memory the card reads between a lock and an unlock of
//! it (`VIbe_game::locks`), and the app's hooks tell of both
//! ([`title_memory_locked`], [`title_memory_unlocked`]). An unlock for
//! writing marks the 64 KiB pages of its window, and their other addresses,
//! told of ([`TOLD`]). Each page an asking then finds written is one of:
//!
//! - told of: an unlock named it since it was last found;
//! - open: inside a window not unlocked yet (the title is writing it now);
//! - missed: neither, found by the kernel's watch or by the guards.
//!
//! If nearly every page is told of, the unlocks can stand in for the
//! askings, which cost some 19 ms a frame half an hour in. If not, the line
//! names where the missed pages lie. A page found while its window is open
//! and told of at the unlock keeps its mark until it is next found, which
//! then counts as told of even if no lock came before that write: the open
//! count says how much that can be.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use super::{Bits, PAGE};

/// The pages told of and not found written since.
static TOLD: Bits = Bits::new();

static ON: AtomicBool = AtomicBool::new(false);

/// How the title states a range written with no lock (`VIbe_game::heap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stated {
    /// A write-back of cached memory names the range.
    WrittenBack,
    /// A page of the transient pool, of a batch of lists being enqueued.
    Enqueued,
    /// What the CPU wrote of a frame heap, at the heaps' flip.
    Flipped,
    /// The streamer's chunks of a resource it has placed, final then.
    Placed,
}

/// The pages stated written and not found written since, by [`Stated`].
static STATED: [Bits; 4] = [Bits::new(), Bits::new(), Bits::new(), Bits::new()];

/// By [`Stated`], since the start: statements, their bytes, pages stated
/// that were not already, and pages found written that only they told of.
static STATED_COUNT: [[AtomicU64; 4]; 4] = [const { [const { AtomicU64::new(0) }; 4] }; 4];

/// [`STATED_COUNT`] at the last line.
static STATED_LAST: Mutex<[[u64; 4]; 4]> = Mutex::new([[0; 4]; 4]);

/// Buffers the title made, since the start: all of them, and those whose
/// memory lies in the streamer's windows.
static MADE: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// [`MADE`] at the last line.
static MADE_LAST: Mutex<[u64; 2]> = Mutex::new([0; 2]);

/// Buffers made in the streamer's windows, by the 4 MiB their memory
/// begins in, since the start.
static MADE_AT: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
const MADE_UNIT: usize = 4 << 20;

/// The title made a buffer whose memory begins at `memory`; `streamed`:
/// in the streamer's windows, and then the same memory's address in the
/// other window if they are apart (counted at both).
pub fn title_buffer_made(memory: usize, streamed: bool, other: Option<usize>) {
    if !on() {
        return;
    }
    MADE[0].fetch_add(1, Relaxed);
    if streamed {
        MADE[1].fetch_add(1, Relaxed);
        let mut at = MADE_AT.lock().unwrap_or_else(|e| e.into_inner());
        *at.get_or_insert_with(HashMap::new).entry(memory / MADE_UNIT).or_default() += 1;
        if let Some(other) = other {
            *at.get_or_insert_with(HashMap::new).entry(other / MADE_UNIT).or_default() += 1;
        }
    }
}

/// Buffers made with memory in `[start, start + len)`, since the start.
fn made_in(start: usize, len: usize) -> u64 {
    let at = MADE_AT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(at) = at.as_ref() else { return 0 };
    (start / MADE_UNIT..(start + len).div_ceil(MADE_UNIT)).map(|u| at.get(&u).copied().unwrap_or(0)).sum()
}

/// The windows outside buffers by their first byte: how often each kind of
/// ask ([`crate::shadow::Ask`]) found or made them, since the start.
static ASKED: Mutex<Option<HashMap<u64, [u64; 5]>>> = Mutex::new(None);

/// The window outside buffers at `start` was asked for by `ask`.
pub(crate) fn window_asked(start: u64, ask: crate::shadow::Ask) {
    if !on() {
        return;
    }
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    asked.get_or_insert_with(HashMap::new).entry(start).or_default()[ask as usize] += 1;
}

/// Who asked for the window at `start`, the most first: (kind, asks).
fn asked_for(asked: &HashMap<u64, [u64; 5]>, start: u64) -> Vec<(crate::shadow::Ask, u64)> {
    let Some(counts) = asked.get(&start) else { return Vec::new() };
    let mut by: Vec<_> = crate::shadow::Ask::ALL.into_iter().map(|a| (a, counts[a as usize])).filter(|&(_, n)| n > 0).collect();
    by.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    by
}

/// Whether the page at `at` lies in one of `textures` (start, bytes; in
/// order of start).
fn in_texture(textures: &[(u64, u64)], at: usize) -> bool {
    let at = at as u64;
    let k = textures.partition_point(|t| t.0 < at + PAGE as u64);
    textures[..k].iter().rev().take(64).any(|t| at < t.0 + t.1)
}

/// The parts of the title's graphics heap by name, as its own globals lay
/// them out ([`title_heap_parts`]): name, first byte, end.
static PARTS: std::sync::RwLock<Vec<(String, usize, usize)>> = std::sync::RwLock::new(Vec::new());

/// Missed pages since the last line, by the part of the heap they lie in.
static MISSED_PART: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

/// Missed pages outside the heap's parts since the last line, by page.
static MISSED_OUTSIDE: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);

/// Whose the missed pages outside the heap's parts are, of what the layer
/// holds there: the title's view heaps, a copy of a title buffer or a
/// window outside buffers (each by its start and size), or none of them
/// (a texture's memory, mostly). The classes' totals, then the largest.
fn owners(pages: HashMap<usize, u64>) -> String {
    let mut spans = crate::shadow::spans();
    spans.sort_unstable_by_key(|s| s.0);
    let span_of = |at: usize| {
        let k = spans.partition_point(|s| (s.0 as usize) < at + PAGE);
        spans[..k].iter().rev().take(4).find(|s| at < (s.0 + s.1) as usize).copied()
    };
    // Where the title placed a texture at any time this run (the layer keeps
    // them all, so memory used for buffers since still counts), in order.
    #[cfg(windows)]
    let mut textures = crate::resource::placed_texture_spans();
    #[cfg(not(windows))]
    let mut textures: Vec<(u64, u64)> = Vec::new();
    textures.sort_unstable();
    let asked = ASKED.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
    let mut classes = [0u64; 4];
    // Of the windows' and the no-copy pages, those in placed textures.
    let mut textured = [0u64; 2];
    // The windows' pages by the kind of ask that asked for the window most.
    let mut by_ask = [0u64; 5];
    let mut by: HashMap<String, u64> = HashMap::new();
    for (page, n) in pages {
        let at = page * PAGE;
        #[cfg(windows)]
        let heap = crate::descriptor::in_shader_heap(at, PAGE);
        #[cfg(not(windows))]
        let heap = false;
        let span = span_of(at).or_else(|| super::elsewhere(at, PAGE).into_iter().flat_map(|(_, others)| others).find_map(span_of));
        let texture = !heap && span.is_none_or(|s| s.2) && in_texture(&textures, at);
        let (class, name) = match span {
            _ if heap => (0, "the view heaps".to_owned()),
            Some((start, len, false)) => (1, format!("buffer {start:#x}+{len:#x}")),
            Some((start, len, true)) => {
                let who = asked_for(&asked, start);
                if let Some(&(ask, _)) = who.first() {
                    by_ask[ask as usize] += n;
                }
                let who = who.iter().map(|(a, k)| format!("{} {k}", a.name())).collect::<Vec<_>>().join(", ");
                let who = if who.is_empty() { "asked by nothing counted".to_owned() } else { format!("asked by {who}") };
                let texture = if texture { "; a texture was placed there" } else { "" };
                (2, format!("window {start:#x}+{len:#x} ({} made; {who}{texture})", made_in(start as usize, len as usize)))
            }
            None if texture => (3, format!("no copy, a texture was placed near {:#x}", at / REGION * REGION)),
            None => (3, format!("no copy, near {:#x}", at / REGION * REGION)),
        };
        classes[class] += n;
        if texture {
            textured[usize::from(class == 3)] += n;
        }
        *by.entry(name).or_default() += n;
    }
    let mut by: Vec<(String, u64)> = by.into_iter().collect();
    by.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let most = by.iter().take(10).map(|(name, n)| format!("{name} {n}")).collect::<Vec<_>>().join(", ");
    let asks = crate::shadow::Ask::ALL.into_iter().map(|a| format!("{} {}", a.name(), by_ask[a as usize])).collect::<Vec<_>>().join(", ");
    format!(
        "; of those in none of its parts: {} in the view heaps, {} in copies of title buffers, {} in windows outside buffers, {} \
         where the layer holds no copy; where the title placed a texture this run (then or since reused): {} of the windows' and {} of the no-copy pages \
         ({} textures placed this run); the windows' pages by who asked for the window most: [{asks}]; the most: [{most}]",
        classes[0], classes[1], classes[2], classes[3], textured[0], textured[1], textures.len()
    )
}

/// The title's graphics heap is laid out so: each part's name, first byte
/// and end. Missed pages are then counted by part.
pub fn title_heap_parts(parts: Vec<(String, usize, usize)>) {
    *PARTS.write().unwrap_or_else(|e| e.into_inner()) = parts;
}

/// The part of the heap the page at `at` lies in, by this address or
/// another the same memory is shown at.
fn part_of(parts: &[(String, usize, usize)], at: usize) -> Option<&str> {
    let named = |a: usize| parts.iter().find(|p| (p.1..p.2).contains(&a) || (a..a + PAGE).contains(&p.1)).map(|p| p.0.as_str());
    named(at).or_else(|| super::elsewhere(at, PAGE).into_iter().flat_map(|(_, others)| others).find_map(named))
}

/// The counts, since the start.
#[derive(Clone, Copy)]
enum C {
    /// Locks that gave memory, and those that did not.
    Locked,
    LockFailed,
    /// Unlocks of a window for writing, for reading, and of none.
    UnlockedWrite,
    UnlockedRead,
    UnlockedNone,
    /// The bytes of the windows unlocked for writing.
    ToldBytes,
    /// Pages told of that were not told of already.
    ToldNew,
    /// Pages found written: told of, open, missed by the watch, missed by
    /// the guards.
    FoundTold,
    FoundOpen,
    MissedWatched,
    MissedGuarded,
    /// Nanoseconds in the hooks' counting.
    HookNs,
    /// Unlocks whose window was not in the open ones.
    Unopened,
}
const COUNTS: usize = C::Unopened as usize + 1;
static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];
/// Unlocks by mode (the record's byte; 7: any other).
static MODES: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

fn add(c: C, n: u64) {
    COUNT[c as usize].fetch_add(n, Relaxed);
}

/// The windows open now, by the record that holds each: its first byte and
/// its end. Sharded by the record: locks come from many threads at once.
const SHARDS: usize = 16;
static OPEN: [Mutex<Vec<(usize, usize, usize)>>; SHARDS] = [const { Mutex::new(Vec::new()) }; SHARDS];

fn shard(record: usize) -> &'static Mutex<Vec<(usize, usize, usize)>> {
    &OPEN[(record.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 60) % SHARDS]
}

/// Missed pages since the last line, by the 2 MiB region they lie in.
static MISSED: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
const REGION: usize = 2 << 20;

/// The hooks are in: count from now on, and log.
pub fn lock_hooks_placed() {
    ON.store(true, Relaxed);
}

/// The hooks of the heap's statements are in: count from now on, and log.
pub fn heap_hooks_placed() {
    ON.store(true, Relaxed);
}

pub(crate) fn on() -> bool {
    ON.load(Relaxed)
}

/// The title states `[at, at + len)` written, with no lock.
pub fn title_memory_stated(at: usize, len: usize, how: Stated) {
    if !on() || at == 0 || len == 0 {
        return;
    }
    let began = std::time::Instant::now();
    let (bits, count) = (&STATED[how as usize], &STATED_COUNT[how as usize]);
    let mut new = 0;
    for page in at / PAGE..at.saturating_add(len).div_ceil(PAGE) {
        new += u64::from(!bits.swap_on(page));
    }
    for (_, others) in super::elsewhere(at, len) {
        for other in others {
            new += u64::from(!bits.swap_on(other / PAGE));
        }
    }
    count[0].fetch_add(1, Relaxed);
    count[1].fetch_add(len as u64, Relaxed);
    count[2].fetch_add(new, Relaxed);
    add(C::HookNs, began.elapsed().as_nanos() as u64);
}

/// The title's lock with the record at `record` gave `[at, at + len)`
/// (`at` 0: it gave nothing).
pub fn title_memory_locked(record: usize, at: usize, len: usize) {
    if !on() {
        return;
    }
    let began = std::time::Instant::now();
    if at == 0 {
        add(C::LockFailed, 1);
    } else {
        add(C::Locked, 1);
        let mut open = shard(record).lock().unwrap_or_else(|e| e.into_inner());
        match open.iter_mut().find(|w| w.0 == record) {
            // Locked again before an unlock: the newer window stands.
            Some(w) => *w = (record, at, at.saturating_add(len)),
            None => open.push((record, at, at.saturating_add(len))),
        }
    }
    add(C::HookNs, began.elapsed().as_nanos() as u64);
}

/// The title's unlock of the record at `record`, which names `[at, at +
/// len)` in mode `mode` (the record's byte).
pub fn title_memory_unlocked(record: usize, at: usize, len: usize, mode: u8) {
    if !on() {
        return;
    }
    let began = std::time::Instant::now();
    MODES[usize::from(mode.min(7))].fetch_add(1, Relaxed);
    {
        let mut open = shard(record).lock().unwrap_or_else(|e| e.into_inner());
        match open.iter().position(|w| w.0 == record) {
            Some(k) => {
                open.swap_remove(k);
            }
            None if at != 0 => add(C::Unopened, 1),
            None => {}
        }
    }
    let writes = (2..=5).contains(&mode);
    if at == 0 || len == 0 {
        add(C::UnlockedNone, 1);
    } else if !writes {
        add(C::UnlockedRead, 1);
    } else {
        add(C::UnlockedWrite, 1);
        add(C::ToldBytes, len as u64);
        let end = at.saturating_add(len);
        let mut new = 0;
        for page in at / PAGE..end.div_ceil(PAGE) {
            new += u64::from(!TOLD.swap_on(page));
        }
        for (_, others) in super::elsewhere(at, len) {
            for other in others {
                new += u64::from(!TOLD.swap_on(other / PAGE));
            }
        }
        add(C::ToldNew, new);
    }
    add(C::HookNs, began.elapsed().as_nanos() as u64);
}

/// An asking found `pages` written (page numbers, and the parts of each),
/// by the guards if `guarded`, by the kernel's watch if not. How many were
/// told of, open and missed.
pub(crate) fn found(pages: &[(usize, u16)], guarded: bool) -> [u64; 3] {
    if !on() || pages.is_empty() {
        return [0; 3];
    }
    let mut untold = Vec::new();
    let mut told = 0;
    for &(page, _) in pages {
        // Every mark is taken; the page counts for the first that had it.
        let by = [TOLD.take(page), STATED[0].take(page), STATED[1].take(page), STATED[2].take(page), STATED[3].take(page)];
        match by {
            [true, ..] => told += 1,
            [_, true, ..] => drop(STATED_COUNT[0][3].fetch_add(1, Relaxed)),
            [_, _, true, ..] => drop(STATED_COUNT[1][3].fetch_add(1, Relaxed)),
            [_, _, _, true, _] => drop(STATED_COUNT[2][3].fetch_add(1, Relaxed)),
            [_, _, _, _, true] => drop(STATED_COUNT[3][3].fetch_add(1, Relaxed)),
            _ => untold.push(page),
        }
    }
    add(C::FoundTold, told);
    if untold.is_empty() {
        return [told, 0, 0];
    }
    let mut windows: Vec<(usize, usize)> = Vec::new();
    for shard in &OPEN {
        let open = shard.lock().unwrap_or_else(|e| e.into_inner());
        windows.extend(open.iter().map(|w| (w.1 / PAGE, w.2.div_ceil(PAGE))));
    }
    let (mut open, mut missed) = (0, 0);
    let mut missed_map = MISSED.lock().unwrap_or_else(|e| e.into_inner());
    let by_region = missed_map.get_or_insert_with(HashMap::new);
    let parts = PARTS.read().unwrap_or_else(|e| e.into_inner());
    let mut by_part = MISSED_PART.lock().unwrap_or_else(|e| e.into_inner());
    let mut outside = MISSED_OUTSIDE.lock().unwrap_or_else(|e| e.into_inner());
    for page in untold.iter().copied() {
        if windows.iter().any(|&(first, last)| (first..last).contains(&page)) {
            open += 1;
        } else {
            missed += 1;
            *by_region.entry(page * PAGE / REGION).or_default() += 1;
            let name = match part_of(&parts, page * PAGE) {
                Some(name) => name,
                None => {
                    *outside.get_or_insert_with(HashMap::new).entry(page).or_default() += 1;
                    "none of its parts"
                }
            };
            *by_part.get_or_insert_with(HashMap::new).entry(name.to_owned()).or_default() += 1;
        }
    }
    add(C::FoundOpen, open);
    add(if guarded { C::MissedGuarded } else { C::MissedWatched }, missed);
    [told, open, missed]
}

/// The counts at the last line, and the frames begun then.
static LAST: Mutex<([u64; COUNTS], u64)> = Mutex::new(([0; COUNTS], 0));

/// The counts since the last line, if the hooks are in.
pub(crate) fn line() -> Option<String> {
    if !on() {
        return None;
    }
    let now: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].load(Relaxed));
    let frames_now = crate::frame::current();
    let (was, frames) = {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let was = std::mem::replace(&mut *last, (now, frames_now));
        (was.0, frames_now.saturating_sub(was.1).max(1) as f64)
    };
    let d = |c: C| now[c as usize] - was[c as usize];
    let all = |c: C| now[c as usize];
    const FOUND: [C; 4] = [C::FoundTold, C::FoundOpen, C::MissedWatched, C::MissedGuarded];
    let since = FOUND.map(d);
    let totals = FOUND.map(all);
    let stated: [[u64; 4]; 4] = std::array::from_fn(|h| std::array::from_fn(|i| STATED_COUNT[h][i].load(Relaxed)));
    let stated_was = std::mem::replace(&mut *STATED_LAST.lock().unwrap_or_else(|e| e.into_inner()), stated);
    let stated_d = |h: usize, i: usize| stated[h][i] - stated_was[h][i];
    let found_since = since.iter().sum::<u64>() + (0..4).map(|h| stated_d(h, 3)).sum::<u64>();
    let found_all = totals.iter().sum::<u64>() + (0..4).map(|h| stated[h][3]).sum::<u64>();
    let pct = |part: u64, of: u64| 100.0 * part as f64 / of.max(1) as f64;
    let since_sum = found_since;
    let since = since.map(|n| (n, since_sum));
    let totals_sum = found_all;
    let mut regions: Vec<(usize, u64)> = MISSED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .map(|m| m.into_iter().collect())
        .unwrap_or_default();
    regions.sort_unstable_by_key(|r| std::cmp::Reverse(r.1));
    let regions = regions
        .iter()
        .take(6)
        .map(|&(r, n)| format!("{:#x} {n}", r * REGION))
        .collect::<Vec<_>>()
        .join(", ");
    let open: usize = OPEN.iter().map(|s| s.lock().unwrap_or_else(|e| e.into_inner()).len()).sum();
    let modes = MODES.iter().map(|m| m.load(Relaxed).to_string()).collect::<Vec<_>>().join("/");
    let mut parts: Vec<(String, u64)> =
        MISSED_PART.lock().unwrap_or_else(|e| e.into_inner()).take().map(|m| m.into_iter().collect()).unwrap_or_default();
    parts.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let parts = parts.iter().take(12).map(|(name, n)| format!("{name} {n}")).collect::<Vec<_>>().join(", ");
    let flips = format!(
        "; {:.1} ranges at flips ({:.2} MB), {:.1}% only they told of (since the start {:.2}%); missed by the heap's part: [{parts}]",
        stated_d(2, 0) as f64 / frames,
        stated_d(2, 1) as f64 / frames / 1e6,
        pct(stated_d(2, 3), found_since),
        pct(stated[2][3], found_all),
    );
    let made: [u64; 2] = std::array::from_fn(|i| MADE[i].load(Relaxed));
    let made_was = std::mem::replace(&mut *MADE_LAST.lock().unwrap_or_else(|e| e.into_inner()), made);
    let flips = flips
        + &format!(
            "; the streamer's placed chunks, per frame: {:.1} ranges ({:.2} MB), {:.1}% only they told of (since the start \
             {:.2}%); buffers made per frame {:.1}, {:.1} in the streamer's windows (since the start {} and {})",
            stated_d(3, 0) as f64 / frames,
            stated_d(3, 1) as f64 / frames / 1e6,
            pct(stated_d(3, 3), found_since),
            pct(stated[3][3], found_all),
            (made[0] - made_was[0]) as f64 / frames,
            (made[1] - made_was[1]) as f64 / frames,
            made[0],
            made[1],
        );
    let outside = MISSED_OUTSIDE.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
    let flips = flips + &owners(outside);
    Some(format!(
        "lock windows (VIbe_LOCK_HOOKS), per frame: {:.0} locks ({:.0} gave nothing), {:.0} unlocks for writing ({:.2} MB), \
         {:.0} for reading, {:.0} of nothing; {:.0} pages told of anew; pages found written {:.0}: {:.1}% told of, {:.1}% in \
         an open window, {:.1}% missed by the watch, {:.1}% by the guards; the hooks' counting {:.3} ms; {open} windows open; \
         since the start, of {} found: {:.2}% told of, {:.2}% open, {:.2}% missed ({} watched, {} guarded); {} pages told of \
         and not found since, {} unlocks of a window never seen opened, unlocks by mode 0-7 {modes}; missed by 2 MiB region: \
         [{regions}]; the heap's statements (VIbe_HEAP_HOOKS), per frame: {:.0} write-backs ({:.2} MB) and {:.0} pages of \
         enqueued batches ({:.2} MB); of the pages found written {:.1}% only write-backs told of and {:.1}% only enqueues; \
         since the start {:.2}% and {:.2}%",
        d(C::Locked) as f64 / frames,
        d(C::LockFailed) as f64 / frames,
        d(C::UnlockedWrite) as f64 / frames,
        d(C::ToldBytes) as f64 / frames / 1e6,
        d(C::UnlockedRead) as f64 / frames,
        d(C::UnlockedNone) as f64 / frames,
        d(C::ToldNew) as f64 / frames,
        since_sum as f64 / frames,
        pct(since[0].0, since[0].1),
        pct(since[1].0, since[1].1),
        pct(since[2].0, since[2].1),
        pct(since[3].0, since[3].1),
        d(C::HookNs) as f64 / 1e6 / frames,
        totals_sum,
        pct(totals[0], totals_sum),
        pct(totals[1], totals_sum),
        pct(totals[2] + totals[3], totals_sum),
        totals[2],
        totals[3],
        all(C::ToldNew).saturating_sub(all(C::FoundTold)),
        all(C::Unopened),
        stated_d(0, 0) as f64 / frames,
        stated_d(0, 1) as f64 / frames / 1e6,
        stated_d(1, 0) as f64 / frames,
        stated_d(1, 1) as f64 / frames / 1e6,
        pct(stated_d(0, 3), found_since),
        pct(stated_d(1, 3), found_since),
        pct(stated[0][3], found_all),
        pct(stated[1][3], found_all),
    ) + &flips)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_names_who_asked_for_it_and_pages_find_their_texture() {
        use crate::shadow::Ask;
        let mut asked = HashMap::new();
        asked.insert(0x10_0000u64, [1, 0, 0, 0, 7]);
        assert_eq!(asked_for(&asked, 0x10_0000), vec![(Ask::HeapView, 7), (Ask::Other, 1)]);
        assert!(asked_for(&asked, 0x20_0000).is_empty());
        let textures = [(0x1_0000u64, 0x2_0000u64), (0x8_0000, 0x1000)];
        assert!(in_texture(&textures, 0x1_0000));
        assert!(in_texture(&textures, 0x2_0000));
        assert!(!in_texture(&textures, 0x3_0000));
        assert!(in_texture(&textures, 0x8_0000));
        assert!(!in_texture(&textures, 0x9_0000));
    }

    #[test]
    fn a_page_is_told_of_open_or_missed() {
        lock_hooks_placed();
        // Far from any memory of the process: no other test's pages, and
        // nothing shown elsewhere.
        let at = 0x6f00_0000_0000usize;
        let page = at / PAGE;
        let record = 0x1234_5670usize;
        // Written in a window still open.
        title_memory_locked(record, at, 3 * PAGE);
        assert_eq!(found(&[(page, u16::MAX)], false), [0, 1, 0]);
        // Told of at the unlock: found once as told of, then missed.
        title_memory_unlocked(record, at, 3 * PAGE, 2);
        assert_eq!(found(&[(page + 1, u16::MAX), (page + 2, u16::MAX)], false), [2, 0, 0]);
        assert_eq!(found(&[(page + 1, u16::MAX)], true), [0, 0, 1]);
        // An unlock for reading tells of nothing; nor does a failed lock.
        title_memory_locked(record, 0, 0);
        title_memory_unlocked(record, at + 8 * PAGE, PAGE, 1);
        title_memory_unlocked(record, 0, 0, 0);
        assert_eq!(found(&[(page + 8, u16::MAX)], false), [0, 0, 1]);
        // A missed page is counted by the part of the heap it lies in.
        title_heap_parts(vec![("frame heap 1, buffer 0".into(), at + 30 * PAGE, at + 32 * PAGE)]);
        assert_eq!(found(&[(page + 31, u16::MAX), (page + 40, u16::MAX)], true), [0, 0, 2]);
        title_memory_stated(at + 31 * PAGE, 8, Stated::Flipped);
        assert_eq!(found(&[(page + 31, u16::MAX)], true), [0, 0, 0]);
        // A statement with no lock tells of its pages, once.
        title_memory_stated(at + 16 * PAGE, 2 * PAGE, Stated::WrittenBack);
        title_memory_stated(at + 17 * PAGE, PAGE, Stated::Enqueued);
        title_memory_stated(at + 20 * PAGE, 100, Stated::Enqueued);
        assert_eq!(found(&[(page + 16, u16::MAX), (page + 17, u16::MAX), (page + 20, u16::MAX)], true), [0, 0, 0]);
        assert_eq!(found(&[(page + 17, u16::MAX)], true), [0, 0, 1]);
        let line = line().expect("on");
        assert!(line.contains("the heap's statements"), "{line}");
        assert!(line.contains("missed by the heap's part"), "{line}");
        assert!(line.contains("where the layer holds no copy"), "{line}");
        assert!(line.contains("lock windows") && line.contains("missed by 2 MiB region"), "{line}");
    }
}
