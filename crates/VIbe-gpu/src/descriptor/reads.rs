//! Which view heap slots shaders read textures through (`VIbe_SLOT_READS=1`,
//! off by default).
//!
//! A texture the title picks by index is read by shaders alone: the host
//! uploads it, looks at it again a few times, and after that nothing tells
//! whether it is drawn. "Not asked for in 30 s" says nothing of such a
//! texture: at the end of the run of 9 hours of 7 December 1.4 GB of the 1.8
//! GB of host copies held by slots alone were not asked for in 30 s, and
//! most may have been on screen. So they could not be let go to make room
//! for new textures, which waited for room for nine hours.
//!
//! With the switch on, every translated program that makes a texture's
//! handle from the view heap also stores 1 at that slot's dword of a buffer
//! of ours in the card's memory (`VIbe_shader::emit::SLOT_READS`, a root
//! UAV). Every [`EVERY`] frames the first draw that binds the buffer copies
//! it into one of two read backs and clears it from a buffer of zeros, in
//! its own list. Once that list's submission has finished, the CPU notes
//! when each slot found read was read ([`read_within`]).
//!
//! What it costs: a store for each texture handle a program makes (to the
//! same dword from every lane that picks the same slot, so no atomic), the
//! copies (8 MB at a million slots), and a look over the read back on the
//! thread that records the draw. A pixel program that stores to an
//! unordered view loses the card's early depth test where the translation
//! does not ask for it (`VIbe_EARLY_DEPTH=1` asks for it where the
//! console's code tests depth first). One more root view for each stage
//! that reads textures.
//!
//! What it changes: the census (`crate::resource::slot_census`) tells how
//! much of what slots alone hold shaders read. And while the card is over
//! the line of the texture queue, slots of placed textures no shader read
//! through for [`UNREAD_SECS`] are made null, the longest unread first
//! ([`let_go_unread`]): their host copies go, and new textures get the
//! room. A slot let go that a shader reads again is due at once and is
//! uploaded whether or not there is room ([`read_again`]); it shows nothing
//! for the frames in between (a look every [`EVERY`] frames, then an
//! upload). In the first short run with the marks (7 December, 13:22) 0.45
//! to 1.6 GB of what slots alone held was not read in 30 s, while the card
//! stood at or over its budget in 64 of 103 looks; over it, Windows moves
//! memory to the PC, and the same pipelines took 24 % longer on the card in
//! the run of 9 hours than in two short runs under it.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;

/// Frames between looks.
const EVERY: u64 = 8;
/// Frames after which a read back recorded into a list that was never
/// submitted (the title dropped it) is used again.
const LOST_FRAMES: u64 = 600;
/// Seconds a slot goes unread before it may be let go.
const UNREAD_SECS: u32 = 60;
/// Between lettings go: the sweep frees what one left before the next is
/// weighed by the card's use.
const LET_GO_EVERY_MS: u64 = 15_000;
/// The most bytes of textures one letting go takes.
const LET_GO_MOST: u64 = 512 << 20;
/// Frames a slot read again is uploaded without room.
const AGAIN_FRAMES: u64 = 600;

struct Buffers {
    marks: ID3D12Resource,
    zeros: ID3D12Resource,
    /// The read backs and their mappings.
    backs: [(ID3D12Resource, *const u32); 2],
    slots: u32,
    gpu: u64,
}

// SAFETY: D3D12 resources are free-threaded; the read backs' mappings are
// read under `STATE`'s lock, and only while no list writes them.
unsafe impl Send for Buffers {}
// SAFETY: as above.
unsafe impl Sync for Buffers {}

/// Where a read back stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    Free,
    /// Copied into by a list recorded in that frame, not yet submitted.
    Recorded(u64),
    /// That list's submission is done once this submission has finished.
    Submitted(u64),
}

struct State {
    backs: [Back; 2],
    /// By slot: when shaders were last found reading it, in seconds from
    /// the start, plus 1 (0: never).
    last: Vec<u32>,
    /// Since the start: looks, and slots found read in them.
    looks: u64,
    found: u64,
    /// When the marks began (as `last`).
    began: u32,
    /// Slots let go ([`let_go_unread`]) and not read since.
    let_go: std::collections::HashSet<u32>,
    /// Slots read again after they were let go, by the frame.
    again: std::collections::HashMap<u32, u64>,
    /// Since the start: slots let go, their bytes, and slots read again.
    went: [u64; 3],
}

static BUFFERS: OnceLock<Buffers> = OnceLock::new();
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The frame of the last copy.
static ROTATED: AtomicU64 = AtomicU64::new(0);

/// Makes the buffers for a view heap of `slots` views and tells the
/// translator to note reads from now on, with `VIbe_SLOT_READS=1`. Called
/// once, before the first program is translated
/// (`super::host::probe_view_limit`). Without the buffers, nothing is noted.
pub(crate) fn start(slots: u32) {
    if !VIbe_shader::emit::slot_reads_asked() {
        return;
    }
    let Some(host) = crate::host::host() else {
        return;
    };
    let bytes = u64::from(slots) * 4;
    let made = (|| {
        let marks = host.uav_buffer(bytes)?;
        crate::host::name(&marks, || "heap slots shaders read textures through".into());
        // Zeros the CPU wrote: the card's own memory is zeroed only when
        // first made resident.
        let (zeros, data) = host.shared_buffer(bytes)?;
        // SAFETY: a fresh mapping of `bytes` bytes.
        unsafe { std::ptr::write_bytes(data, 0, bytes as usize) };
        crate::host::name(&zeros, || "zeros for the heap slots read".into());
        let back = || -> Option<(ID3D12Resource, *const u32)> {
            let b = host.read_back_buffer(bytes)?;
            crate::host::name(&b, || "heap slots read, read back".into());
            let mut data = std::ptr::null_mut();
            // SAFETY: a read back buffer, mapped for good.
            unsafe { b.Map(0, None, Some(&mut data)) }.ok()?;
            (!data.is_null()).then_some((b, data.cast_const().cast::<u32>()))
        };
        let backs = [back()?, back()?];
        // SAFETY: a live buffer.
        let gpu = unsafe { marks.GetGPUVirtualAddress() };
        Some(Buffers { marks, zeros, backs, slots, gpu })
    })();
    let Some(buffers) = made else {
        tracing::warn!(slots, "VIbe_SLOT_READS=1: no buffers for the heap slots read; shaders note nothing");
        return;
    };
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(State {
        backs: [Back::Free; 2],
        last: vec![0; slots as usize],
        looks: 0,
        found: 0,
        began: (crate::host::coarse_ms() / 1000) as u32 + 1,
        let_go: Default::default(),
        again: Default::default(),
        went: [0; 3],
    });
    if BUFFERS.set(buffers).is_ok() {
        VIbe_shader::emit::set_slot_reads(true);
        tracing::info!(
            slots,
            every_frames = EVERY,
            "VIbe_SLOT_READS=1: shaders note the heap slots they read textures through"
        );
    }
}

/// For a draw that binds the buffer (`SLOT_READS`), recorded into `list`:
/// the buffer's address. Every [`EVERY`] frames the first such draw copies
/// the buffer to a free read back and clears it, ahead of itself. None
/// without the buffer (then the draw must not run: its shaders would store
/// through an unbound view).
pub(crate) fn bind(list: &crate::host::HostList) -> Option<u64> {
    let buffers = BUFFERS.get()?;
    let frame = crate::frame::current();
    let last = ROTATED.load(Relaxed);
    if frame >= last + EVERY && ROTATED.compare_exchange(last, frame, Relaxed, Relaxed).is_ok() {
        rotate(buffers, list, frame);
    }
    Some(buffers.gpu)
}

fn rotate(buffers: &Buffers, list: &crate::host::HostList, frame: u64) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(state) = state.as_mut() else {
        return;
    };
    take(buffers, state, frame);
    let Some(k) = state.backs.iter().position(|&b| b == Back::Free) else {
        return;
    };
    let bytes = u64::from(buffers.slots) * 4;
    let back = &buffers.backs[k].0;
    let l = &list.list;
    let (common, source, dest) =
        (D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST);
    // SAFETY: an open list; live buffers of `bytes` bytes each. What the
    // list's shaders stored so far lands first (the barrier on all unordered
    // views); the buffers are promoted out of the common state by their
    // first use in the list, and the marks go back to it for the draws.
    unsafe {
        l.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    pResource: std::mem::ManuallyDrop::new(None),
                }),
            },
        }]);
        l.CopyBufferRegion(back, 0, &buffers.marks, 0, bytes);
        l.ResourceBarrier(&[crate::host::transition(&buffers.marks, source, dest)]);
        l.CopyBufferRegion(&buffers.marks, 0, &buffers.zeros, 0, bytes);
        l.ResourceBarrier(&[crate::host::transition(&buffers.marks, dest, common)]);
    }
    state.backs[k] = Back::Recorded(frame);
    list.defer_host(move || {
        // Ours is not in the line yet: one past all begun and queued.
        let stamp = crate::host::retire_stamp() + 1;
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = state.as_mut()
            && state.backs[k] == Back::Recorded(frame)
        {
            state.backs[k] = Back::Submitted(stamp);
        }
    });
}

/// Notes what the read backs whose lists have run hold.
fn take(buffers: &Buffers, state: &mut State, frame: u64) {
    let now = (crate::host::coarse_ms() / 1000) as u32 + 1;
    for k in 0..2 {
        match state.backs[k] {
            Back::Submitted(stamp) if crate::host::gpu_finished(stamp) => {}
            Back::Recorded(at) if frame > at + LOST_FRAMES => {
                state.backs[k] = Back::Free;
                continue;
            }
            _ => continue,
        }
        // SAFETY: the mapping holds a dword per slot; the list that wrote it
        // has run, and no other writes it until it is free again.
        let marks = unsafe { std::slice::from_raw_parts(buffers.backs[k].1, state.last.len()) };
        state.found += fold(&mut state.last, marks, now);
        state.looks += 1;
        if !state.let_go.is_empty() {
            let again: Vec<u32> =
                state.let_go.iter().copied().filter(|&i| marks.get(i as usize).is_some_and(|&m| m != 0)).collect();
            // (Without the heap now, they are found again at a later look.)
            if !again.is_empty()
                && super::with_view_heap(|heap| again.iter().for_each(|&i| heap.texture_slot_read_again(i, frame)))
                    .is_some()
            {
                for i in again {
                    state.let_go.remove(&i);
                    state.again.insert(i, frame);
                    state.went[2] += 1;
                }
            }
        }
        state.again.retain(|_, &mut at| frame <= at + AGAIN_FRAMES);
        state.backs[k] = Back::Free;
    }
}

/// Whether slot `index` was let go and read again lately: the pass over
/// textures picked by index uploads it whether or not the card has room
/// (it is on screen; what was let go made the room).
pub(crate) fn read_again(index: u32, frame: u64) -> bool {
    if BUFFERS.get().is_none() {
        return false;
    }
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.as_ref().and_then(|s| s.again.get(&index)).is_some_and(|&at| frame <= at + AGAIN_FRAMES)
}

/// With the card `over` bytes over the line of the texture queue: makes
/// null the slots of placed textures no shader read through for
/// [`UNREAD_SECS`], the longest unread first, until their textures' bytes
/// pass `over` (at most [`LET_GO_MOST`]; once every [`LET_GO_EVERY_MS`]).
/// The sweep (`crate::resource::let_go_idle`) lets their host copies go
/// once nothing else holds them. Called by the slot census's thread.
pub(crate) fn let_go_unread(over: u64) {
    static LAST_MS: AtomicU64 = AtomicU64::new(0);
    if over == 0 || BUFFERS.get().is_none() {
        return;
    }
    let now_ms = crate::host::coarse_ms();
    let last = LAST_MS.load(Relaxed);
    if now_ms < last + LET_GO_EVERY_MS || LAST_MS.compare_exchange(last, now_ms, Relaxed, Relaxed).is_err() {
        return;
    }
    let order = {
        let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(state) = state.as_ref() else {
            return;
        };
        oldest_unread(&state.last, state.began, (now_ms / 1000) as u32 + 1, UNREAD_SECS)
    };
    let want = over.min(LET_GO_MOST);
    let (mut slots, mut bytes) = (Vec::new(), 0u64);
    let made = super::with_view_heap(|heap| {
        for i in order {
            if bytes >= want {
                break;
            }
            if let Some(b) = heap.texture_slot_unread(i) {
                slots.push(i);
                bytes += b;
            }
        }
    });
    if made.is_none() || slots.is_empty() {
        return;
    }
    let n = slots.len();
    {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = state.as_mut() {
            state.let_go.extend(slots);
            state.went[0] += n as u64;
            state.went[1] += bytes;
        }
    }
    tracing::info!(
        slots = n,
        mb = bytes >> 20,
        over_mb = over >> 20,
        "slots of textures no shader read for {UNREAD_SECS} s let go, the card being over the line of the texture queue (VIbe_SLOT_READS=1)"
    );
}

/// The slots in `last` (as [`State::last`]) unread for `secs` seconds at
/// `now`, the longest unread first; those never read only once the marks
/// have run that long (since `began`).
fn oldest_unread(last: &[u32], began: u32, now: u32, secs: u32) -> Vec<u32> {
    let never = now >= began + secs;
    let mut order: Vec<(u32, u32)> = last
        .iter()
        .enumerate()
        .filter(|&(_, &t)| if t == 0 { never } else { t + secs <= now })
        .map(|(i, &t)| (t, i as u32))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, i)| i).collect()
}

/// Notes `now` for each slot `marks` says was read; how many.
fn fold(last: &mut [u32], marks: &[u32], now: u32) -> u64 {
    let mut found = 0;
    for (last, &mark) in last.iter_mut().zip(marks) {
        if mark != 0 {
            *last = now;
            found += 1;
        }
    }
    found
}

/// The slots shaders read through within the last `secs` seconds, or None
/// without the switch.
pub(crate) fn read_within(secs: u64) -> Option<Vec<u32>> {
    BUFFERS.get()?;
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = state.as_ref()?;
    let now = crate::host::coarse_ms() / 1000 + 1;
    let since = now.saturating_sub(secs) as u32;
    Some(
        state
            .last
            .iter()
            .enumerate()
            .filter(|&(_, &t)| t != 0 && t >= since)
            .map(|(i, _)| i as u32)
            .collect(),
    )
}

/// For the census, since the start: looks, slots found read in them,
/// slots let go, their bytes, and slots read again after.
pub(crate) fn counts() -> [u64; 5] {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.as_ref().map_or([0; 5], |s| [s.looks, s.found, s.went[0], s.went[1], s.went[2]])
}

#[cfg(test)]
mod tests {
    use super::{fold, oldest_unread};

    #[test]
    fn the_longest_unread_go_first_and_the_never_read_once_the_marks_ran_long_enough() {
        // Read at 5, at 90, never, at 20; now 100, 60 s unread.
        let last = [5, 90, 0, 20];
        assert_eq!(oldest_unread(&last, 1, 100, 60), [2, 0, 3], "never read first (0), then by when");
        assert_eq!(oldest_unread(&last, 50, 100, 60), [0, 3], "the marks ran 50 s: the never read stay");
    }

    #[test]
    fn a_read_slot_takes_the_time_and_the_others_keep_theirs() {
        let mut last = vec![0, 5, 5, 0];
        assert_eq!(fold(&mut last, &[1, 0, 1, 0], 9), 2);
        assert_eq!(last, [9, 5, 9, 0]);
    }
}
