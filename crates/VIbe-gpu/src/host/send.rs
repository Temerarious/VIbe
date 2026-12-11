//! What goes up to copies in the card's memory goes up as it was when its
//! submission was prepared (`VIbe_SEND_OWN`, on by default; `0`: as
//! before).
//!
//! The sends were copies out of the copies' CPU sides, which the card makes
//! when it comes to the submission. By then later submissions are prepared
//! (two frames of them with `VIbe_RELAY`), and their refreshes have
//! written the same CPU sides: the earlier submission's shaders then read a
//! later one's bytes. For what the title's CPU writes that is as on the
//! console (it does not write what the card still reads). But the title's
//! own buffer copies are commands in its lists, and those are done by us
//! when a submission is prepared: "a value to a buffer, a draw that reads
//! it" in one submission and the same with another value in the next is
//! ordinary, and both draws read the second value.
//!
//! So each submission's bytes are taken out of the CPU sides into memory of
//! the submission's own when they are taken from the dirty lists, and the
//! card copies them from there. Runs of a few words, which a refresh that
//! sends only what changed makes many of, go as pairs of offset and value,
//! stored by one dispatch per copy; the others as a copy each.

use super::*;
use crate::shadow::Shadow;

pub(super) fn own() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_SEND_OWN").is_none_or(|v| v != "0"))
}

/// Runs up to this many bytes go as pairs.
const SHORT: usize = 256;

/// Whether a run of `len` bytes at offset `at` of a copy goes as pairs.
fn short(at: usize, len: usize) -> bool {
    len <= SHORT && at.is_multiple_of(4) && len.is_multiple_of(4)
}

/// Whether a run of `len` bytes at offset `at` of a copy in the card's memory
/// is no copy command of its own, but pairs of one dispatch.
pub(crate) fn goes_as_words(at: usize, len: usize) -> bool {
    own() && short(at, len)
}

/// Whether the title's bytes that go in under flights' writes
/// (`Shadow::merge_under_writes`) go in by whole words
/// (`VIbe_UNDER_WORDS=0`: by the bytes that changed, as before).
///
/// By bytes nearly every run (a float's three low bytes) was a copy command
/// of its own, and a submission with more than 4,096 of them stood until the
/// flights had landed: 4 to 14 ms of a steady frame (session play-1125-0203:
/// "more changed runs than a submission sends up"), for some 20 KB. Whole
/// words are pairs of one dispatch, and are not counted.
///
/// A word is taken to be the title's or the shaders', not shared: where the
/// title changed a byte of a word of which a flight's shader writes another
/// byte, that byte is as it was before the flight. The landing rests on the
/// same ([`crate::shadow::exact_back`]).
pub(crate) fn words_under() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| own() && std::env::var_os("VIbe_UNDER_WORDS").is_none_or(|v| v != "0"))
}

const SCATTER: &str = r#"
#define RS "RootConstants(num32BitConstants=2, b0), SRV(t0), UAV(u0)"
cbuffer Part : register(b0) { uint at; uint count; };
ByteAddressBuffer pairs : register(t0);
RWByteAddressBuffer card : register(u0);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= count) return;
    uint2 p = pairs.Load2(at + id.x * 8u);
    card.Store(p.x, p.y);
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

fn pass(host: &Host) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let code = compile(SCATTER, windows::core::s!("main"), windows::core::s!("cs_5_1")).ok()?;
        // SAFETY: the code lives through the calls; the root signature is
        // inside it.
        unsafe {
            let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code).ok()?;
            let pso: ID3D12PipelineState = host
                .device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                })
                .ok()?;
            name(&pso, || "VIbe: changed words sent to the card".into());
            Some(Pass { root, pso })
        }
    })
    .as_ref()
}

/// Memory a submission's sends come from, mapped.
pub(super) struct Memory {
    buffer: ID3D12Resource,
    data: usize,
    size: u64,
    /// Memory the CPU reads fast too ([`read_memory`]), kept apart.
    read: bool,
}

// SAFETY: a D3D12 object (free-threaded) and its mapping, with one owner.
unsafe impl Send for Memory {}

impl Memory {
    /// Where it is mapped.
    pub(super) fn data(&self) -> *mut u8 {
        self.data as *mut u8
    }
}

/// What submissions that have run gave back.
static SPARE: Mutex<Vec<Memory>> = Mutex::new(Vec::new());

/// The same, of [`read_memory`].
static READ_SPARE: Mutex<Vec<Memory>> = Mutex::new(Vec::new());

/// Whether title memory read for the sends of windows (`crate::sparse::step`)
/// is read into memory the card copies from, and not into memory of ours that
/// is then copied again into the submission's own (`VIbe_SEND_FROM_READ=1`;
/// off by default). Those are most of what goes up in a world frame (some
/// 60 MB of 50-60), and the second copy was most of the 4-6 ms a frame of
/// taking the sends. The card gets the same bytes either way. The memory is
/// the PC's, cached for the CPU (the tiles' look for zeros reads it), and the
/// card reads it over the bus as it reads the submission's own.
pub(crate) fn from_read() -> bool {
    own() && crate::asked_for!("VIbe_SEND_FROM_READ")
}

/// Memory for `size` bytes of title memory read for the sends of windows
/// ([`from_read`]), kept by the submission until it has run.
pub(super) fn read_memory(host: &Host, size: u64) -> Option<Memory> {
    {
        let mut spare = READ_SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let fit = spare.iter().enumerate().filter(|(_, m)| m.size >= size).min_by_key(|(_, m)| m.size).map(|(i, _)| i);
        if let Some(i) = fit {
            return Some(spare.swap_remove(i));
        }
    }
    let size = size.max(4 << 20).next_power_of_two();
    let (buffer, data) = host.shared_buffer(size)?;
    name(&buffer, || "title memory read for a submission's sends".into());
    Some(Memory {
        buffer,
        data: data as usize,
        size,
        read: true,
    })
}

/// At most this much is kept (of the card's memory, with [`on_card`]).
fn kept() -> u64 {
    if on_card() { 256 << 20 } else { 768 << 20 }
}

/// Whether the memory lies in the card's memory, written by the CPU through
/// the bus (`VIbe_SEND_BAR=1`): the copies on the card's drawing queue, which
/// nothing overlaps, then cross no bus. In a captured frame they took 5.4 ms of
/// the card's 30 (342 copies), and take 0.4 this way; but filling it takes the
/// submitting thread 8-9 ms a frame instead of 3 (73-93 MB, run card-3 against
/// card-1), so it is a loss while the card waits for that thread: off by
/// default.
fn on_card() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_SEND_BAR").is_some_and(|v| v == "1"))
}

fn memory(host: &Host, size: u64) -> Option<Memory> {
    {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let fit = spare.iter().enumerate().filter(|(_, m)| m.size >= size).min_by_key(|(_, m)| m.size).map(|(i, _)| i);
        if let Some(i) = fit {
            return Some(spare.swap_remove(i));
        }
    }
    // By doubles, so that the next of about this size finds it: what
    // submissions send differs from frame to frame.
    let size = size.max(8 << 20).next_power_of_two();
    let mapped = if on_card() { host.mapped_card_buffer(size, false) } else { None };
    let (buffer, data) = match mapped {
        Some(made) => made,
        None => host.upload_buffer(size)?,
    };
    name(&buffer, || "bytes a submission sends up".into());
    Some(Memory {
        buffer,
        data: data as usize,
        size,
        read: false,
    })
}

/// The submission has run (or the memory was not used).
pub(super) fn give_back(memory: Memory) {
    // (Memory the card reads in the PC's memory takes its whole size out of
    // the PC's: less of it is kept.)
    let (spare, most) = if memory.read { (&READ_SPARE, 256 << 20) } else { (&SPARE, kept()) };
    let mut spare = spare.lock().unwrap_or_else(|e| e.into_inner());
    spare.push(memory);
    spare.sort_by_key(|m| std::cmp::Reverse(m.size));
    while spare.iter().map(|m| m.size).sum::<u64>() > most {
        spare.remove(0);
    }
}

/// Since the last frame-rate line: bytes copied, runs copied, words stored,
/// microseconds of taking them out of the CPU sides; bytes of those copied
/// by the card from where title memory was read ([`from_read`]), not taken.
pub(super) static STATS: [std::sync::atomic::AtomicU64; 5] = [const { std::sync::atomic::AtomicU64::new(0) }; 5];

/// A range that goes up as a copy of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    /// Its offset in the copy, and its bytes.
    at: usize,
    len: usize,
    /// Where the card copies it from: in the submission's own memory, or
    /// (`read`) in the memory title memory was read into.
    from: u64,
    read: bool,
    /// Where its bytes are now: they are taken into the submission's own
    /// memory at `from`, unless `read`.
    source: usize,
}

/// The ranges of `ranges` that go as copies, for a copy whose CPU side is at
/// `cpu_side`: their bytes are there, or where `sources` says (per range).
/// `read`: the memory title memory was read into (address, bytes); a range
/// whose bytes lie in it is copied by the card from there. The others take
/// room in the submission's own memory from `used` on, which is moved on.
fn runs_of(ranges: &[(usize, usize)], cpu_side: usize, sources: Option<&[usize]>, read: Option<(usize, usize)>, used: &mut u64) -> Vec<Run> {
    let mut runs = Vec::new();
    for (i, &(a, b)) in ranges.iter().enumerate() {
        if short(a, b - a) {
            continue;
        }
        let len = b - a;
        let source = sources.map_or(cpu_side + a, |at| at[i]);
        match read {
            Some((start, size)) if sources.is_some() && source >= start && source + len <= start + size => {
                runs.push(Run { at: a, len, from: (source - start) as u64, read: true, source });
            }
            _ => {
                runs.push(Run { at: a, len, from: *used, read: false, source });
                *used += (len as u64).next_multiple_of(16);
            }
        }
    }
    runs
}

/// Bytes of a piece of work of the copies into the submission's own memory.
const COPY_JOB: usize = 256 << 10;

/// `moves` (from, to, bytes) as pieces of work of about `most` bytes each:
/// long ones cut, short ones together, in order. The same bytes go to the
/// same places.
fn jobs_of(moves: &[(usize, usize, usize)], most: usize) -> Vec<Vec<(usize, usize, usize)>> {
    let mut jobs = Vec::new();
    let mut job = Vec::new();
    let mut bytes = 0;
    for &(from, to, len) in moves {
        let mut done = 0;
        while done < len {
            let n = (most - bytes).min(len - done);
            job.push((from + done, to + done, n));
            done += n;
            bytes += n;
            if bytes >= most {
                jobs.push(std::mem::take(&mut job));
                bytes = 0;
            }
        }
    }
    if !job.is_empty() {
        jobs.push(job);
    }
    jobs
}

/// One copy's sends: ranges copied, and its pairs (where in the memory, how
/// many).
struct Copy {
    runs: Vec<Run>,
    pairs: (u64, u32),
}

/// Where a submission's bytes are taken to.
pub(super) struct Own {
    memory: Memory,
    /// Where title memory was read for windows' sends, if the card copies
    /// some of them from there ([`from_read`]).
    read: Option<Memory>,
    copies: Vec<Copy>,
}

/// Runs whose pairs are one piece of work.
const RUNS_AT_A_TIME: usize = 4096;

/// Takes what `dirty` sends up out of the CPU sides, or from where
/// `sources` says the bytes of an entry's ranges are (windows whose CPU's
/// side is not written, `crate::sparse`). `read`: the memory those were read
/// into, if the card can copy from it ([`from_read`]); it is kept by what
/// this returns if any send comes from it, and left where it is if not.
pub(super) fn take(
    host: &Host,
    dirty: &[(std::sync::Arc<Shadow>, Vec<(usize, usize)>)],
    sources: &crate::sparse::Sources,
    read: &mut Option<Memory>,
) -> Option<Own> {
    let began = std::time::Instant::now();
    pass(host)?;
    // Runs of whole words of the copy: only those are pairs. (A byte beside
    // them in a word may be the card's.)
    let short = |&(a, b): &(usize, usize)| short(a, b - a);
    let room = read.as_ref().map(|m| (m.data, m.size as usize));
    let mut at = 0u64;
    let mut copies = Vec::with_capacity(dirty.len());
    for (entry, (shadow, ranges)) in dirty.iter().enumerate() {
        let runs = runs_of(ranges, shadow.card_data() as usize, sources.of(entry), room, &mut at);
        let words: usize = ranges.iter().filter(|r| short(r)).map(|r| (r.1 - r.0) / 4).sum();
        copies.push(Copy { runs, pairs: (at, words as u32) });
        at += (words as u64 * 8).next_multiple_of(16);
    }
    let from_read = copies.iter().any(|c| c.runs.iter().any(|r| r.read));
    if at == 0 && !from_read {
        return None;
    }
    let memory = memory(host, at)?;
    let moves: Vec<(usize, usize, usize)> = copies
        .iter()
        .flat_map(|c| c.runs.iter().filter(|r| !r.read).map(|r| (r.source, memory.data + r.from as usize, r.len)))
        .collect();
    // Per piece of work: the entry, its first range's number, the ranges,
    // and where their pairs go.
    let mut work: Vec<(usize, usize, &[(usize, usize)], usize)> = Vec::new();
    for (entry, ((_, ranges), copy)) in dirty.iter().zip(&copies).enumerate() {
        // (80,000 runs of some words a frame: in pieces of work.)
        let mut to = memory.data + copy.pairs.0 as usize;
        for (n, ranges) in ranges.chunks(RUNS_AT_A_TIME).enumerate() {
            let words: usize = ranges.iter().filter(|r| short(r)).map(|r| (r.1 - r.0) / 4).sum();
            if words > 0 {
                work.push((entry, n * RUNS_AT_A_TIME, ranges, to));
                to += words * 8;
            }
        }
    }
    let one = |i: usize| {
        let (entry, first, ranges, to) = work[i];
        let cpu_side = dirty[entry].0.card_data() as usize;
        let at = sources.of(entry);
        let mut to = to as *mut [u32; 2];
        for (j, &(a, b)) in ranges.iter().enumerate().filter(|(_, r)| short(r)) {
            // Where offset 0 of the copy would be for this range's bytes.
            let from = match at {
                Some(at) => at[first + j].wrapping_sub(a),
                None => cpu_side,
            };
            for offset in (a..b).step_by(4) {
                // SAFETY: inside the copy's mapping (its CPU side, which
                // the thread that asked, and waits, alone writes in these
                // ranges), or inside what `crate::sparse::step` read for
                // this range; and inside the memory, which has room for
                // every pair, a piece of work's behind the last one's.
                unsafe {
                    let word = (from.wrapping_add(offset) as *const u32).read_unaligned();
                    to.write([offset as u32, word]);
                    to = to.add(1);
                }
            }
        }
    };
    // The copies into the memory in pieces too, beside the pairs: a
    // submission's are some 2 MB, which went on this thread alone (4-6 ms a
    // frame).
    let jobs = jobs_of(&moves, COPY_JOB);
    let all = |i: usize| match i.checked_sub(work.len()) {
        None => one(i),
        Some(j) => {
            for &(from, to, n) in &jobs[j] {
                // SAFETY: a range's bytes in a copy's CPU side or in what
                // `crate::sparse::step` read, as for the pairs; into the
                // memory, at the room its run was given, which no other
                // piece of work writes.
                unsafe { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, n) };
            }
        }
    };
    crate::land::each_under(work.len() + jobs.len(), &all);
    let runs = copies.iter().flat_map(|c| &c.runs);
    STATS[0].fetch_add(runs.clone().map(|r| r.len as u64).sum(), Ordering::Relaxed);
    STATS[1].fetch_add(runs.clone().count() as u64, Ordering::Relaxed);
    STATS[2].fetch_add(copies.iter().map(|c| u64::from(c.pairs.1)).sum(), Ordering::Relaxed);
    STATS[4].fetch_add(runs.filter(|r| r.read).map(|r| r.len as u64).sum(), Ordering::Relaxed);
    STATS[3].fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
    let read = if from_read { read.take() } else { None };
    Some(Own { memory, read, copies })
}

impl Own {
    /// Records the sends into `list`; the copies that `looked` says are in
    /// `COPY_DEST`, the others in the common state. Those with a "before" are
    /// left readable by compute shaders.
    ///
    /// # Safety
    /// An open list of ours, whose compute state is set anew behind this.
    pub(super) unsafe fn record(
        &self,
        host: &Host,
        list: &ID3D12GraphicsCommandList,
        dirty: &[(std::sync::Arc<Shadow>, Vec<(usize, usize)>)],
        looked: impl Fn(&Shadow) -> bool,
    ) {
        let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let dest = D3D12_RESOURCE_STATE_COPY_DEST;
        let (mut first, mut last) = (Vec::new(), Vec::new());
        for ((shadow, _), copy) in dirty.iter().zip(&self.copies) {
            for run in &copy.runs {
                let from = match (&self.read, run.read) {
                    (Some(read), true) => &read.buffer,
                    _ => &self.memory.buffer,
                };
                // SAFETY: the caller's; live buffers, ranges inside them.
                unsafe { list.CopyBufferRegion(&shadow.buffer, run.at as u64, from, run.from, run.len as u64) };
            }
            let mut state = (looked(shadow) || !copy.runs.is_empty()).then_some(dest);
            if copy.pairs.1 > 0 {
                if let Some(was) = state {
                    first.push(transition(&shadow.buffer, was, write));
                }
                state = Some(write);
            }
            let hashed = shadow.card_sides().is_some_and(|(_, before, _)| before.is_some());
            if let Some(was) = state
                && hashed
                && (!copy.runs.is_empty() || copy.pairs.1 > 0)
            {
                last.push(transition(&shadow.buffer, was, read));
            }
        }
        // SAFETY: the caller's; live objects.
        unsafe {
            if !first.is_empty() {
                list.ResourceBarrier(&first);
            }
            if let Some(pass) = pass(host)
                && self.copies.iter().any(|c| c.pairs.1 > 0)
            {
                list.SetComputeRootSignature(&pass.root);
                list.SetPipelineState(&pass.pso);
                list.SetComputeRootShaderResourceView(1, self.memory.buffer.GetGPUVirtualAddress());
                for ((shadow, _), copy) in dirty.iter().zip(&self.copies).filter(|(_, c)| c.pairs.1 > 0) {
                    list.SetComputeRootUnorderedAccessView(2, shadow.buffer.GetGPUVirtualAddress());
                    const MOST: u32 = 64 * D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION;
                    let (at, words) = copy.pairs;
                    let mut done = 0;
                    while done < words {
                        let n = (words - done).min(MOST);
                        let constants = [at as u32 + done * 8, n];
                        list.SetComputeRoot32BitConstants(0, 2, constants.as_ptr().cast(), 0);
                        list.Dispatch(n.div_ceil(64), 1, 1);
                        done += n;
                    }
                }
            }
            if !last.is_empty() {
                list.ResourceBarrier(&last);
            }
        }
    }

    /// The memory, to be kept until the submission has run.
    pub(super) fn memory(self) -> Vec<Memory> {
        std::iter::once(self.memory).chain(self.read).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{COPY_JOB, Run, jobs_of, runs_of};

    /// What the card ends with in a copy of `len` bytes: the runs copied from
    /// the submission's own memory (filled by `moves`) or from the memory
    /// title memory was read into.
    fn sent(len: usize, runs: &[Run], moves: &[(usize, usize, usize)], own: &[u8], read: &[u8]) -> Vec<u8> {
        for &(from, to, n) in moves {
            // SAFETY: the test's own buffers.
            unsafe { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, n) };
        }
        let mut card = vec![0u8; len];
        for r in runs {
            let from = if r.read { &read[r.from as usize..] } else { &own[r.from as usize..] };
            card[r.at..r.at + r.len].copy_from_slice(&from[..r.len]);
        }
        card
    }

    #[test]
    fn runs_copied_from_where_title_memory_was_read_send_the_same_bytes() {
        let title: Vec<u8> = (0..1u32 << 16).map(|i| (i * 7 + i / 251) as u8).collect();
        // Long ranges and short ones (those go as pairs, not here).
        let ranges = [(0usize, 300usize), (512, 516), (1000, 5000), (6000, 6008), (8192, 40000), (40004, 40404)];
        // Read one after the other, as `crate::sparse::step` reads them.
        let mut read = Vec::new();
        let mut places = Vec::new();
        for &(a, b) in &ranges {
            places.push(read.len());
            read.extend_from_slice(&title[a..b]);
        }
        let base = read.as_ptr() as usize;
        let at: Vec<usize> = places.iter().map(|p| base + p).collect();
        let mut expected = vec![0u8; title.len()];
        for &(a, b) in ranges.iter().filter(|r| !super::short(r.0, r.1 - r.0)) {
            expected[a..b].copy_from_slice(&title[a..b]);
        }
        for room in [None, Some((base, read.len()))] {
            let mut used = 0;
            let runs = runs_of(&ranges, 0, Some(&at), room, &mut used);
            assert_eq!(runs.len(), 4);
            assert_eq!(runs.iter().all(|r| r.read), room.is_some());
            assert_eq!(used == 0, room.is_some());
            let mut own = vec![0u8; used as usize + 16];
            let to = own.as_mut_ptr() as usize;
            let moves: Vec<_> = runs.iter().filter(|r| !r.read).map(|r| (r.source, to + r.from as usize, r.len)).collect();
            assert_eq!(sent(title.len(), &runs, &moves, &own, &read), expected);
        }
    }

    #[test]
    fn runs_of_a_cpu_side_or_outside_what_was_read_are_taken_as_before() {
        let side: Vec<u8> = (0..20000u32).map(|i| (i ^ (i >> 5)) as u8).collect();
        let ranges = [(4usize, 1004usize), (2000, 2004), (3000, 9001)];
        let read = vec![0u8; 64];
        let room = Some((read.as_ptr() as usize, read.len()));
        // A CPU side: never from what was read.
        let mut used = 0;
        let runs = runs_of(&ranges, side.as_ptr() as usize, None, room, &mut used);
        assert!(runs.iter().all(|r| !r.read));
        assert_eq!(runs.iter().map(|r| (r.at, r.len)).collect::<Vec<_>>(), [(4, 1000), (3000, 6001)]);
        assert_eq!(runs[1].from, 1008);
        assert_eq!(used, 1008 + 6016);
        let mut own = vec![0u8; used as usize];
        let to = own.as_mut_ptr() as usize;
        let moves: Vec<_> = runs.iter().map(|r| (r.source, to + r.from as usize, r.len)).collect();
        let card = sent(side.len(), &runs, &moves, &own, &read);
        assert_eq!(card[4..1004], side[4..1004]);
        assert_eq!(card[3000..9001], side[3000..9001]);
        // Bytes elsewhere (a tile's image): taken.
        let at = [side.as_ptr() as usize + 4, side.as_ptr() as usize + 2000, side.as_ptr() as usize + 3000];
        let mut again = 0;
        let runs = runs_of(&ranges, 0, Some(&at), room, &mut again);
        assert!(runs.iter().all(|r| !r.read));
        assert_eq!(again, used);
    }

    #[test]
    fn copies_in_pieces_of_work_put_the_same_bytes_in_the_same_places() {
        let from: Vec<u8> = (0..3 * COPY_JOB as u32 + 999).map(|i| (i * 13 + 5) as u8).collect();
        let f = from.as_ptr() as usize;
        let mut whole = vec![0u8; from.len() + 4096];
        let mut cut = whole.clone();
        let moves = |to: usize| {
            vec![
                (f, to + 16, 10),
                (f + 100, to + 32, 2 * COPY_JOB + 77),
                (f + 2 * COPY_JOB + 200, to + 2 * COPY_JOB + 200, COPY_JOB + 500),
                (f + 7, to + 3 * COPY_JOB + 800, 3),
            ]
        };
        for (from, to, n) in moves(whole.as_mut_ptr() as usize) {
            // SAFETY: the test's own buffers.
            unsafe { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, n) };
        }
        let cuts = moves(cut.as_mut_ptr() as usize);
        let jobs = jobs_of(&cuts, COPY_JOB);
        assert_eq!(jobs.len(), 4);
        assert!(jobs.iter().all(|j| j.iter().map(|m| m.2).sum::<usize>() <= COPY_JOB));
        assert_eq!(jobs.iter().flatten().map(|m| m.2).sum::<usize>(), cuts.iter().map(|m| m.2).sum::<usize>());
        // In any order, as the threads do them.
        for job in jobs.iter().rev() {
            for &(from, to, n) in job {
                // SAFETY: the test's own buffers.
                unsafe { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, n) };
            }
        }
        assert_eq!(cut, whole);
        assert!(jobs_of(&[], COPY_JOB).is_empty());
    }
}
