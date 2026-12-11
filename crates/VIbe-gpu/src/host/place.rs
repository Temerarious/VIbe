//! The title's buffer copies, done on the card at their place in the list
//! (`VIbe_COPIES_IN_PLACE`, on by default; `0`: all at submission, on the
//! CPU, as before).
//!
//! A buffer copy was done in title memory when its list was submitted, before
//! any draw of the submission ran, and the host copies refreshed after it.
//! That is another order than the list's: draws ahead of the copy read what
//! it put; of two copies to the same bytes with a draw behind each, both
//! draws read the second; a source that a dispatch of the same submission
//! writes first was read as it was before it; and a destination the
//! submissions in the air still read changed under them (where its host copy
//! has one side only, `crate::shadow::card_all`).
//!
//! Now the list copies, in the destination's host copy: out of the source's
//! host copy where shaders write that one, else out of upload memory of the
//! list that takes the source's bytes when the list is submitted (a source
//! shaders never wrote is the title's CPU's, or a copy's put there earlier in
//! the submission). What is written there is a shader's write from then on:
//! the bytes are declared, and what the card made of them is put into title
//! memory before the title is told of the submission.
//!
//! Title memory takes the copy at submission as well, as it did: fills of
//! upload memory, textures and host copies that lie over the same bytes read
//! it there. The reference of the destination's host copy takes the same
//! bytes ([`Shadow::placed_copy`]), so what the landing finds is what the card
//! made of them afterwards (a counter copied to zero and counted up; a source
//! that a shader wrote in between), and nothing is sent up over it. Where
//! flights in the air may write the source or the destination this is left to
//! the landing: what they wrote is not in title memory yet, and what they
//! will put there must not stand over this copy's bytes. If a step of the
//! submission reads the destination on the CPU, it waits for them instead
//! ([`Placed::waits`]).
//!
//! Copies to memory that has no host copy yet are done as before: nothing on
//! the card has read or written it. So are those of more than 8 MiB out of
//! memory shaders do not write (streaming).

use super::*;
use crate::shadow::Shadow;

pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_COPIES_IN_PLACE").is_none_or(|v| v != "0"))
}

fn moved_back() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_PLACED_STATE").is_none_or(|v| v != "0"))
}

/// The most bytes copied out of memory shaders do not write.
const MOST: usize = 8 << 20;

/// Since the last frame-rate line: copies at their place, their bytes, those
/// out of a host copy, and texture copies out of one.
pub(super) static STATS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// What the CPU does at submission for a copy at its place in a list.
pub(super) struct Placed {
    pub(super) dst: usize,
    pub(super) src: usize,
    pub(super) len: usize,
    /// The destination's host copy.
    pub(super) shadow: std::sync::Arc<Shadow>,
    /// Upload memory the list copies from, to be given the source's bytes.
    from: Option<usize>,
}

impl Placed {
    /// Whether flights that write `written` are waited for.
    pub(super) fn waits(&self, written: &[(usize, usize)]) -> Waits {
        let source = touches(written, self.src, self.src + self.len);
        if source && self.from.is_some() {
            return Waits::Yes;
        }
        match source || touches(written, self.dst, self.dst + self.len) {
            true => Waits::ForReaders,
            false => Waits::No,
        }
    }

    /// At submission, in the order of the steps: the list's upload memory
    /// takes the source's bytes and, if `free` (no flight in the air may write
    /// source or destination), title memory at the destination does. Gives
    /// the bytes if it took them.
    pub(super) fn prepare(&self, free: bool) -> Option<Vec<u8>> {
        if !free && self.from.is_none() {
            return None;
        }
        let mut bytes = vec![0u8; self.len];
        // (What is not there reads as zeros, as any copy's source.)
        copy_mapped(bytes.as_mut_ptr(), self.src as *const u8, self.len, false);
        if let Some(to) = self.from {
            // SAFETY: the list's own upload memory of that many bytes.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), to as *mut u8, self.len) };
        }
        if !free {
            return None;
        }
        copy_mapped(self.dst as *mut u8, bytes.as_ptr(), self.len, true);
        crate::watch::wrote(self.dst, self.len);
        // Title memory that is not all there was left alone.
        let mut there = vec![0u8; self.len];
        (read_into(self.dst as *const u8, &mut there) && there == bytes).then_some(bytes)
    }
}

/// Whether a copy waits for flights before its submission is prepared: not;
/// yes, as it takes a source on the CPU that they may write; or only if
/// another step of the submission reads its destination on the CPU.
pub(super) enum Waits {
    No,
    ForReaders,
    Yes,
}

/// Whether a step of `runs` reads one of `ranges` on the CPU.
pub(super) fn read_by(runs: &[&HostList], mut ranges: Vec<(usize, usize)>) -> bool {
    join_ranges(&mut ranges, []);
    runs.iter().any(|list| {
        list.deferred().copies.iter().any(|step| match step {
            &Step::Copy(_, src, len) | &Step::Fill(_, src, len, _) => touches(&ranges, src, src + len),
            Step::Texture(staging) => {
                let (at, len) = staging.memory();
                touches(&ranges, at, at + len)
            }
            &Step::Plane((at, len), _) => touches(&ranges, at, at.saturating_add(len)),
            Step::Host(_, (from, to)) => touches(&ranges, *from, *to),
            Step::Placed(p) => p.from.is_some() && touches(&ranges, p.src, p.src + p.len),
            _ => false,
        })
    })
}

/// From the older build: whether a fill whose bytes a copy at its place earlier in the
/// same list wrote reads them from that copy's source ([`forward`]);
/// `VIbe_FILL_FORWARD=0`: as before.
fn forward_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_FILL_FORWARD").is_none_or(|v| v != "0"))
}

/// Since the last frame-rate line, fills lying wholly inside the
/// destination of a copy at its place earlier in their list: read from its
/// source instead; not, as shaders write its source; not, as a step between
/// writes its source or what the fill reads.
pub(super) static FORWARDS: [std::sync::atomic::AtomicU64; 3] = [const { std::sync::atomic::AtomicU64::new(0) }; 3];

/// Where a fill of `[src, src + len)` recorded behind `steps`
/// reads title memory at submission.
///
/// Every frame the title copies a few hundred bytes of constants into its
/// ring with a buffer copy, done at its place in the list, and a constant
/// buffer view of 32 bytes behind it in the same list reads them (run
/// 011948 of the older build). The ring lies in the heap the skinning passes declare written
/// whole, so the fill waits for flights, and done on the card in front of
/// the lists it would read the ring before the copy wrote it
/// (`card_steps::BEHIND_PLACED`): the submission stood 65-91 ms a frame.
///
/// What the fill reads there is what the copy put: the copy's source at
/// the same offset, as the copy took it. Where the copy took its source on
/// the CPU at submission (`from`: its list's upload memory, the source not
/// written by shaders) and no step between them writes the source or the
/// fill's bytes in title memory, the fill reads the source then too: the
/// same bytes, with no flight in the way of the copy's destination. Else
/// the fill reads where it did.
pub(super) fn forward(steps: &[Step], index: &mut StepIndex, src: usize, len: usize) -> usize {
    if !forward_on() || len == 0 || !on() {
        return src;
    }
    let (at, counted, _) = forwarded(index.seen(steps), src, len);
    if let Some(i) = counted {
        FORWARDS[i].fetch_add(1, Ordering::Relaxed);
    }
    at
}

/// Since the last frame-rate line: constant fills done on the card at their
/// place ([`HostList::constants_in_place`]), and those that could not be (no
/// buffer for them).
pub(super) static IN_PLACE: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// The constants buffer of each list by address: the recording's epoch, the
/// buffer, and the bytes handed out ([`HostList::constant_piece`]).
static PIECES: std::sync::Mutex<std::collections::BTreeMap<usize, (u64, ID3D12Resource, u64)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The copy at its place whose destination holds all of `[src, src + len)`
/// for a fill recorded behind `steps`, where its source is a host copy
/// shaders write (so [`forward`] cannot read it on the CPU) and no step
/// between writes the fill's bytes: that copy's destination host copy.
fn covering_on_card(steps: &[Step], index: &mut StepIndex, src: usize, len: usize) -> Option<std::sync::Arc<Shadow>> {
    if !forward_on() || len == 0 || !on() {
        return None;
    }
    let (_, counted, from_end) = forwarded(index.seen(steps), src, len);
    if counted != Some(1) {
        return None;
    }
    let at = *index.relevant.get(index.relevant.len().checked_sub(1 + from_end?)?)? as usize;
    match steps.get(at) {
        Some(Step::Placed(p)) => Some(p.shadow.clone()),
        _ => None,
    }
}

/// What [`forwarded`] makes of one step.
fn seen_of(step: &Step) -> Seen {
    match step {
        Step::Placed(p) => Seen::Placed { dst: p.dst, src: p.src, len: p.len, cpu: p.from.is_some() },
        &Step::Copy(dst, _, len) => Seen::Writes(dst, len),
        Step::Run(_) => Seen::Run,
        _ => Seen::Other,
    }
}

/// The places of a list's steps that [`forwarded`]
/// looks at (copies at their place, copies, work of ours), kept beside the
/// steps. Every constant buffer a table holds was a fill whose walk went
/// back over every step before it, most of them other fills (run
/// 20261204-001038 of the older build: 141 ms a frame summed over threads making such slots).
/// The others count for nothing in the walk, so walking only these gives
/// the same answer. Steps pushed since the last walk are looked at first;
/// [`StepIndex::forget`] when steps are put in between (`take_coming`). A
/// list's reset makes a new one with its new steps.
#[derive(Default)]
pub(super) struct StepIndex {
    scanned: usize,
    relevant: Vec<u32>,
}

impl StepIndex {
    /// The steps that count, in order, as [`forwarded`] sees them.
    fn seen<'a>(&'a mut self, steps: &'a [Step]) -> impl DoubleEndedIterator<Item = Seen> + 'a {
        if self.scanned > steps.len() {
            self.forget();
        }
        for (i, step) in steps.iter().enumerate().skip(self.scanned) {
            if !matches!(seen_of(step), Seen::Other) {
                self.relevant.push(i as u32);
            }
        }
        self.scanned = steps.len();
        self.relevant.iter().map(|&i| seen_of(&steps[i as usize]))
    }

    /// Steps were put in among those already looked at: look again.
    pub(super) fn forget(&mut self) {
        self.scanned = 0;
        self.relevant.clear();
    }
}

/// A step as [`forwarded`] sees it.
#[derive(Clone, Copy, Debug)]
enum Seen {
    /// A copy at its place; `cpu`: its source is taken on the CPU at
    /// submission.
    Placed { dst: usize, src: usize, len: usize, cpu: bool },
    /// Writes title memory at submission (destination, bytes).
    Writes(usize, usize),
    /// May write anything.
    Run,
    Other,
}

/// [`forward`] over `steps` in recorded order: where the fill reads, which
/// of [`FORWARDS`] counts it (none: no copy at its place holds its bytes),
/// and that copy's place counted from the last step (0: the last).
fn forwarded(steps: impl DoubleEndedIterator<Item = Seen>, src: usize, len: usize) -> (usize, Option<usize>, Option<usize>) {
    let fill = (src, src + len);
    let meet = |a: (usize, usize), b: (usize, usize)| a.0 < b.1 && b.0 < a.1;
    // What the steps behind the copy write in title memory at submission.
    let mut written: Vec<(usize, usize)> = Vec::new();
    for (back, step) in steps.rev().enumerate() {
        match step {
            Seen::Placed { dst, src: from, len: n, cpu } => {
                let to = (dst, dst + n);
                if dst <= fill.0 && fill.1 <= to.1 {
                    let from_range = (from, from + n);
                    if !cpu {
                        return (src, Some(1), Some(back));
                    }
                    if meet(from_range, to) || written.iter().any(|&w| meet(w, from_range) || meet(w, fill)) {
                        return (src, Some(2), Some(back));
                    }
                    return (from + (src - dst), Some(0), Some(back));
                }
                if meet(to, fill) {
                    return (src, None, None);
                }
                written.push(to);
            }
            Seen::Writes(dst, n) => {
                if meet((dst, dst + n), fill) {
                    return (src, None, None);
                }
                written.push((dst, dst + n));
            }
            Seen::Run => return (src, None, None),
            Seen::Other => {}
        }
    }
    (src, None, None)
}

/// Everything recorded so far is done, and seen, before what follows.
///
/// # Safety
/// An open list.
unsafe fn wait_for_all(host: &Host, list: &ID3D12GraphicsCommandList) {
    static ENHANCED: OnceLock<bool> = OnceLock::new();
    let enhanced = *ENHANCED.get_or_init(|| {
        let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        // SAFETY: a feature structure of its size.
        let known = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS12,
                (&raw mut o).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32,
            )
        };
        known.is_ok() && o.EnhancedBarriersSupported.as_bool()
    });
    // SAFETY: the caller's.
    unsafe {
        if enhanced && let Ok(list) = list.cast::<ID3D12GraphicsCommandList7>() {
            let all = [D3D12_GLOBAL_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL,
                SyncAfter: D3D12_BARRIER_SYNC_ALL,
                AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
                AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
            }];
            list.Barrier(&[D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_GLOBAL,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 {
                    pGlobalBarriers: all.as_ptr(),
                },
            }]);
            return;
        }
        let alias = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_ALIASING,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Aliasing: std::mem::ManuallyDrop::new(D3D12_RESOURCE_ALIASING_BARRIER {
                    pResourceBefore: std::mem::ManuallyDrop::new(None),
                    pResourceAfter: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        let uav = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    pResource: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        list.ResourceBarrier(&[alias, uav]);
    }
}

/// The host copy of `[src, src + len)` if shaders write it: what it holds at
/// a place in a list is not what title memory holds at submission.
fn shaders_own(src: usize, len: usize) -> Option<std::sync::Arc<Shadow>> {
    crate::shadow::peek(src as u64, len as u64).filter(|s| s.written() && !s.in_place())
}

impl HostList {
    /// Copies `len` bytes of title memory at `src` to `dst`, at this place of
    /// the list (see the file). `false` if it is to be done at submission.
    pub(crate) fn place_copy(&self, dst: usize, src: usize, len: usize) -> bool {
        if !on() {
            return false;
        }
        let Some(host) = host() else {
            return false;
        };
        let Some(to) = crate::shadow::peek(dst as u64, len as u64).filter(|s| !s.in_place()) else {
            return false;
        };
        let own = shaders_own(src, len);
        let scratch = match &own {
            Some(_) => None,
            None if len <= MOST => match self.scratch_at(len as u64) {
                Some(scratch) => Some(scratch),
                None => return false,
            },
            None => return false,
        };
        let at = to.offset(dst as u64);
        // What the title's CPU wrote around and under it so far goes first.
        to.refresh(self, dst as u64, len as u64);
        // SAFETY (both): an open list; live buffers (the list holds the
        // copies and its scratch memory), ranges inside them.
        unsafe { wait_for_all(host, &self.list) };
        match (&own, &scratch) {
            (Some(from), _) => {
                from.refresh(self, src as u64, len as u64);
                let offset = from.offset(src as u64);
                if from.buffer.as_raw() == to.buffer.as_raw() {
                    let Some(between) = self.between(host, len as u64) else {
                        return false;
                    };
                    unsafe {
                        self.list.CopyBufferRegion(&between, 0, &from.buffer, offset, len as u64);
                        let between_read = transition(&between, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE);
                        if moved_back() {
                            self.list.ResourceBarrier(&[
                                between_read,
                                transition(&to.buffer, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                            ]);
                        } else {
                            self.list.ResourceBarrier(&[between_read]);
                        }
                        wait_for_all(host, &self.list);
                        self.list.CopyBufferRegion(&to.buffer, at, &between, 0, len as u64);
                    }
                } else {
                    unsafe { self.list.CopyBufferRegion(&to.buffer, at, &from.buffer, offset, len as u64) };
                }
                STATS[2].fetch_add(1, Ordering::Relaxed);
            }
            (None, Some((from, offset, _))) => unsafe {
                self.list.CopyBufferRegion(&to.buffer, at, from, *offset, len as u64);
            },
            (None, None) => return false,
        }
        if moved_back() {
            unsafe { self.list.ResourceBarrier(&[transition(&to.buffer, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON)]) };
        }
        unsafe { wait_for_all(host, &self.list) };
        STATS[0].fetch_add(1, Ordering::Relaxed);
        STATS[1].fetch_add(len as u64, Ordering::Relaxed);
        to.gpu_writes(self, dst as u64, len as u64);
        let mut deferred = self.deferred();
        deferred.copies.push(Step::Placed(Placed {
            dst,
            src,
            len,
            shadow: to,
            from: scratch.map(|s| s.2 as usize),
        }));
        deferred.title_written();
        self.changed_something();
        true
    }

    /// For a copy of `[src, src + len)` into a texture: a buffer (readable by
    /// copies) that holds what shaders wrote there, at this place of the list.
    /// `None` where shaders do not write it.
    pub(crate) fn place_source(&self, src: usize, len: usize) -> Option<ID3D12Resource> {
        if !on() {
            return None;
        }
        let host = host()?;
        let from = shaders_own(src, len)?;
        let between = self.between(host, len as u64)?;
        from.refresh(self, src as u64, len as u64);
        STATS[3].fetch_add(1, Ordering::Relaxed);
        // SAFETY: an open list; live buffers, ranges inside them.
        unsafe {
            wait_for_all(host, &self.list);
            self.list.CopyBufferRegion(&between, 0, &from.buffer, from.offset(src as u64), len as u64);
            self.list.ResourceBarrier(&[transition(&between, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            wait_for_all(host, &self.list);
        }
        Some(between)
    }
    /// A constant fill of `[src, src + len)` done on the card at
    /// this place of the list, if a copy at its place earlier in the list
    /// put all its bytes in its destination's host copy and its source is a
    /// host copy shaders write ([`covering_on_card`]): the buffer and card
    /// address the fill's own slot is to show, and nothing is left to do at
    /// submission. `None`: as before.
    ///
    /// Such a fill could be done neither on the CPU (its bytes are the
    /// card's) nor on the card in front of the submission (before the copy
    /// wrote them), and its submission waited 65-91 ms a frame for the
    /// flights (the older build's runs 011948, 014322: 9 a frame). Here it is read where the
    /// console's view reads it, behind the copy and whatever shaders wrote
    /// there after it.
    pub(crate) fn constants_in_place(&self, src: usize, len: usize) -> Option<(ID3D12Resource, u64)> {
        let shadow = {
            let mut deferred = self.deferred();
            let d = &mut *deferred;
            covering_on_card(&d.copies, &mut d.step_index, src, len)?
        };
        let host = host()?;
        let Some((buffer, at)) = self.constant_piece(host, len as u64) else {
            IN_PLACE[1].fetch_add(1, Ordering::Relaxed);
            return None;
        };
        // SAFETY: an open list; live buffers (the list holds both), ranges
        // inside them.
        unsafe {
            wait_for_all(host, &self.list);
            self.list.CopyBufferRegion(&buffer, at, &shadow.buffer, shadow.offset(src as u64), len as u64);
            self.list.ResourceBarrier(&[transition(
                &buffer,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER,
            )]);
        }
        // (The copy's step holds the host copy until the list is reset.)
        IN_PLACE[0].fetch_add(1, Ordering::Relaxed);
        // SAFETY: a live buffer.
        let gpu = unsafe { buffer.GetGPUVirtualAddress() } + at;
        Some((buffer, gpu))
    }

    /// 256-byte aligned room for `len` bytes in a card buffer of this
    /// recording: one buffer of 64 KiB a recording, more when it is full.
    /// Each piece is written once, so the buffer's state goes from copy
    /// destination to constants piece by piece (the promotion from the
    /// common state covers its first use; later pieces go back first).
    fn constant_piece(&self, host: &Host, len: u64) -> Option<(ID3D12Resource, u64)> {
        const SIZE: u64 = 64 << 10;
        if len > SIZE {
            return None;
        }
        let key = (std::ptr::from_ref(self) as usize, self.epoch());
        let mut pieces = PIECES.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = match pieces.get(&key.0) {
            Some((epoch, _, used)) => *epoch != key.1 || used + len > SIZE,
            None => true,
        };
        if fresh {
            let buffer = host.uav_buffer(SIZE)?;
            name(&buffer, || "constants read at their place".into());
            self.keep(&buffer);
            pieces.insert(key.0, (key.1, buffer, 0));
        } else if let Some((_, buffer, _)) = pieces.get(&key.0) {
            // Back from constants for the next piece's copy.
            // SAFETY: an open list; a live buffer the list holds.
            unsafe {
                self.list.ResourceBarrier(&[transition(
                    buffer,
                    D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                )]);
            }
        }
        let (_, buffer, used) = pieces.get_mut(&key.0)?;
        let at = *used;
        *used = (at + len).next_multiple_of(256);
        Some((buffer.clone(), at))
    }

    /// A buffer on the card for this recording alone.
    fn between(&self, host: &Host, len: u64) -> Option<ID3D12Resource> {
        let buffer = host.uav_buffer(len.next_multiple_of(1 << 16))?;
        name(&buffer, || "bytes between copies".into());
        self.keep(&buffer);
        Some(buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::{Seen, forwarded};

    fn fwd(steps: impl DoubleEndedIterator<Item = Seen>, src: usize, len: usize) -> (usize, Option<usize>) {
        let (at, counted, _) = forwarded(steps, src, len);
        (at, counted)
    }

    fn placed(dst: usize, src: usize, len: usize, cpu: bool) -> Seen {
        Seen::Placed { dst, src, len, cpu }
    }

    /// Walking only the steps that are not `Other` gives the same
    /// place, count and copy as walking them all, over random lists.
    #[test]
    fn walking_the_steps_that_count_gives_the_same_answer() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n) as usize
        };
        for _ in 0..20_000 {
            let len = next(40);
            let all: Vec<Seen> = (0..len)
                .map(|_| match next(10) {
                    0..=4 => Seen::Other,
                    5..=6 => placed(next(8) * 64, 4096 + next(8) * 64, 64 + next(3) * 64, next(2) == 0),
                    7..=8 => Seen::Writes(next(16) * 64, 64),
                    _ => Seen::Run,
                })
                .collect();
            let kept: Vec<usize> = (0..len).filter(|&i| !matches!(all[i], Seen::Other)).collect();
            let (src, n) = (next(10) * 32, 32 + next(2) * 32);
            let (a0, c0, b0) = forwarded(all.iter().copied(), src, n);
            let (a1, c1, b1) = forwarded(kept.iter().map(|&i| all[i]), src, n);
            assert_eq!((a0, c0), (a1, c1), "{all:?} {src} {n}");
            // The copy found: the same step either way.
            let full = b0.map(|b| len - 1 - b);
            let indexed = b1.map(|b| kept[kept.len() - 1 - b]);
            assert_eq!(full, indexed, "{all:?} {src} {n}");
        }
    }

    /// The index over real steps follows pushes, and `forget` after steps
    /// are put in between; and a timing of the walk over many fills.
    #[test]
    fn the_index_follows_the_steps() {
        use super::super::Step;
        let mut steps: Vec<Step> = Vec::new();
        let mut index = super::StepIndex::default();
        let relevant = |steps: &[Step]| -> Vec<u32> {
            steps.iter().enumerate().filter(|(_, s)| !matches!(super::seen_of(s), Seen::Other)).map(|(i, _)| i as u32).collect()
        };
        for i in 0..3000usize {
            if i % 50 == 0 {
                steps.push(Step::Copy(i * 64, 0, 64));
            } else {
                steps.push(Step::Fill(0, i * 64, 64, None));
            }
            if i % 7 == 0 {
                let _ = index.seen(&steps).count();
                assert_eq!(index.relevant, relevant(&steps));
            }
        }
        steps.splice(10..10, [Step::Copy(1, 2, 3), Step::Fill(0, 0, 1, None)]);
        index.forget();
        let _ = index.seen(&steps).count();
        assert_eq!(index.relevant, relevant(&steps));
        let began = std::time::Instant::now();
        for _ in 0..1000 {
            let _ = forwarded(steps.iter().map(super::seen_of), 1 << 40, 32);
        }
        let full = began.elapsed();
        let began = std::time::Instant::now();
        for _ in 0..1000 {
            let _ = forwarded(index.seen(&steps), 1 << 40, 32);
        }
        let indexed = began.elapsed();
        println!(
            "a walk over {} steps ({} that count): all {:.2} us, indexed {:.2} us",
            steps.len(),
            index.relevant.len(),
            full.as_secs_f64() * 1e3,
            indexed.as_secs_f64() * 1e3
        );
    }

    /// A fill inside a copy at its place earlier in its list reads the copy's
    /// source, at the same offset, when that is taken on the CPU and nothing
    /// between writes it or the fill's bytes.
    #[test]
    fn fills_read_through_copies_at_their_place() {
        // The ring case: 0x200 bytes copied to 0x4000, 32 read at 0x40b0.
        let ring = [Seen::Other, placed(0x4000, 0x9000, 0x200, true), Seen::Other];
        assert_eq!(fwd(ring.into_iter(), 0x40b0, 0x20), (0x90b0, Some(0)));
        // Not wholly inside: as before.
        assert_eq!(fwd(ring.into_iter(), 0x41f0, 0x20), (0x41f0, None));
        // A source shaders write.
        assert_eq!(fwd([placed(0x4000, 0x9000, 0x200, false)].into_iter(), 0x40b0, 0x20), (0x40b0, Some(1)));
        // A copy between writes the source, or the fill's bytes.
        let between = [placed(0x4000, 0x9000, 0x200, true), Seen::Writes(0x9100, 8)];
        assert_eq!(fwd(between.into_iter(), 0x40b0, 0x20), (0x40b0, Some(2)));
        let over = [placed(0x4000, 0x9000, 0x200, true), Seen::Writes(0x40b8, 4)];
        assert_eq!(fwd(over.into_iter(), 0x40b0, 0x20), (0x40b0, None));
        // A copy elsewhere between them is no matter.
        let apart = [placed(0x4000, 0x9000, 0x200, true), Seen::Writes(0x20000, 64)];
        assert_eq!(fwd(apart.into_iter(), 0x40b0, 0x20), (0x90b0, Some(0)));
        // Work that may write anything, and a copy onto itself.
        let run = [placed(0x4000, 0x9000, 0x200, true), Seen::Run];
        assert_eq!(fwd(run.into_iter(), 0x40b0, 0x20), (0x40b0, None));
        assert_eq!(fwd([placed(0x4000, 0x4100, 0x200, true)].into_iter(), 0x40b0, 0x20), (0x40b0, Some(2)));
        // The latest copy at its place counts: a newer one over part of the
        // fill stops it.
        let newer = [placed(0x4000, 0x9000, 0x200, true), placed(0x40c0, 0xa000, 0x10, true)];
        assert_eq!(fwd(newer.into_iter(), 0x40b0, 0x20), (0x40b0, None));
        let newest = [placed(0x4000, 0x9000, 0x200, true), placed(0x4080, 0xa000, 0x100, true)];
        assert_eq!(fwd(newest.into_iter(), 0x40b0, 0x20), (0xa030, Some(0)));
        // Which copy it is, counted from the last step: the card's way finds
        // it there.
        let card = [placed(0x4000, 0x9000, 0x200, false), Seen::Other, Seen::Writes(0x20000, 64)];
        assert_eq!(forwarded(card.into_iter(), 0x40b0, 0x20), (0x40b0, Some(1), Some(2)));
    }

    /// What copies with two sides cost to make (ignored: a measurement for
    /// `VIbe_CARD_ALL`): buffers of 64 KiB on the card and in the PC's
    /// memory.
    #[test]
    #[ignore]
    fn small_buffers_cost() {
        let Some(host) = super::host() else {
            return;
        };
        const N: usize = 1000;
        let used = || host.video_memory().map_or(0, |m| m[1] >> 20);
        let before = used();
        let t = std::time::Instant::now();
        let card: Vec<_> = (0..N).map(|_| host.uav_buffer(1 << 16)).collect();
        let card_us = t.elapsed().as_micros() as f64 / N as f64;
        let after = used();
        let t = std::time::Instant::now();
        let pc: Vec<_> = (0..N).map(|_| host.shared_buffer(1 << 16)).collect();
        let pc_us = t.elapsed().as_micros() as f64 / N as f64;
        println!(
            "{N} buffers of 64 KiB: on the card {card_us:.0} us each, {} MB of its memory; in the PC's memory {pc_us:.0} us each",
            after.saturating_sub(before)
        );
        drop((card, pc));
    }

    #[test]
    #[ignore = "wants the card"]
    fn placed_state_probe() {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
        use windows::Win32::Graphics::Direct3D::ID3DBlob;
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
        use windows::Win32::Graphics::Dxgi::*;
        use windows::core::{Interface, s};
        const SOURCE: &str = r#"
#define RS "SRV(t0), UAV(u0)"
ByteAddressBuffer from : register(t0);
RWByteAddressBuffer to : register(u0);
[RootSignature(RS)]
[numthreads(1, 1, 1)]
void main() { to.Store(0, from.Load(0)); }
"#;
        unsafe {
            let mut layer: Option<ID3D12Debug> = None;
            D3D12GetDebugInterface(&mut layer).expect("Direct3D's debug layer (Graphics Tools) is on this PC");
            layer.expect("the debug layer").EnableDebugLayer();
            let factory: IDXGIFactory6 = CreateDXGIFactory1().expect("a factory");
            let adapter: IDXGIAdapter3 = factory.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).expect("the card");
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).expect("a device");
            let device = device.expect("a device");
            let info: ID3D12InfoQueue = device.cast().expect("the debug layer's messages");
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).expect("a queue");
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).expect("an allocator");
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).expect("a list");
            list.Close().expect("the list closes");
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).expect("a fence");
            let mut waited = 0u64;
            let mut run = |list: &ID3D12GraphicsCommandList| {
                list.Close().expect("the list closes");
                queue.ExecuteCommandLists(&[Some(list.cast().expect("a list"))]);
                waited += 1;
                queue.Signal(&fence, waited).expect("a signal");
                fence.SetEventOnCompletion(waited, windows::Win32::Foundation::HANDLE::default()).expect("the card ran the list");
            };
            let mut code: Option<ID3DBlob> = None;
            D3DCompile(SOURCE.as_ptr().cast(), SOURCE.len(), s!("probe"), None, None, s!("main"), s!("cs_5_1"), 0, 0, &mut code, None)
                .expect("the pass compiles");
            let code = code.expect("the pass");
            let bytes = std::slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes).expect("a root signature");
            let pso: ID3D12PipelineState = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() },
                    ..Default::default()
                })
                .expect("a pipeline");
            const SIZE: u64 = 1 << 16;
            let buffer = |kind: D3D12_HEAP_TYPE, flags: D3D12_RESOURCE_FLAGS, state: D3D12_RESOURCE_STATES| -> ID3D12Resource {
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: SIZE,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    Flags: flags,
                    ..Default::default()
                };
                let mut made: Option<ID3D12Resource> = None;
                device
                    .CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made)
                    .expect("a buffer");
                made.expect("a buffer")
            };
            let none = D3D12_RESOURCE_FLAG_NONE;
            let shaders_write = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
            let upload = buffer(D3D12_HEAP_TYPE_UPLOAD, none, D3D12_RESOURCE_STATE_GENERIC_READ);
            let mut up = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut up)).expect("upload memory maps");
            let back = buffer(D3D12_HEAP_TYPE_READBACK, none, D3D12_RESOURCE_STATE_COPY_DEST);
            let mut seen = std::ptr::null_mut();
            back.Map(0, None, Some(&mut seen)).expect("the read-back buffer maps");
            let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
            let enhanced = device
                .CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS12, (&raw mut o).cast(), size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32)
                .is_ok()
                && o.EnhancedBarriersSupported.as_bool();
            let wait = |list: &ID3D12GraphicsCommandList| {
                if enhanced && let Ok(list) = list.cast::<ID3D12GraphicsCommandList7>() {
                    let all = [D3D12_GLOBAL_BARRIER {
                        SyncBefore: D3D12_BARRIER_SYNC_ALL,
                        SyncAfter: D3D12_BARRIER_SYNC_ALL,
                        AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
                        AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
                    }];
                    list.Barrier(&[D3D12_BARRIER_GROUP {
                        Type: D3D12_BARRIER_TYPE_GLOBAL,
                        NumBarriers: 1,
                        Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: all.as_ptr() },
                    }]);
                } else {
                    list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
                        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
                        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                        Anonymous: D3D12_RESOURCE_BARRIER_0 {
                            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }),
                        },
                    }]);
                }
            };
            let mut results = Vec::new();
            for (moved_back, value) in [(false, 0x1111_1111u32), (true, 0x2222_2222u32)] {
                let to = buffer(D3D12_HEAP_TYPE_DEFAULT, shaders_write, D3D12_RESOURCE_STATE_COMMON);
                let out = buffer(D3D12_HEAP_TYPE_DEFAULT, shaders_write, D3D12_RESOURCE_STATE_COMMON);
                up.cast::<u32>().write_volatile(value);
                info.ClearStoredMessages();
                allocator.Reset().expect("the allocator resets");
                list.Reset(&allocator, None).expect("the list resets");
                list.CopyBufferRegion(&to, 0, &upload, 0, 256);
                if moved_back {
                    list.ResourceBarrier(&[super::transition(&to, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON)]);
                }
                wait(&list);
                list.SetComputeRootSignature(&root);
                list.SetPipelineState(&pso);
                list.SetComputeRootShaderResourceView(0, to.GetGPUVirtualAddress());
                list.SetComputeRootUnorderedAccessView(1, out.GetGPUVirtualAddress());
                list.Dispatch(1, 1, 1);
                run(&list);
                allocator.Reset().expect("the allocator resets");
                list.Reset(&allocator, None).expect("the list resets");
                list.CopyBufferRegion(&back, 0, &out, 0, 4);
                run(&list);
                let got = seen.cast::<u32>().read_volatile();
                let (mut of_the_rule, mut others) = (0, Vec::new());
                for i in 0..info.GetNumStoredMessages() {
                    let mut len = 0;
                    let _ = info.GetMessage(i, None, &mut len);
                    let mut bytes = vec![0u8; len];
                    let message = bytes.as_mut_ptr().cast::<D3D12_MESSAGE>();
                    if info.GetMessage(i, Some(message), &mut len).is_ok() {
                        let m = &*message;
                        let text = String::from_utf8_lossy(std::slice::from_raw_parts(m.pDescription, m.DescriptionByteLength.saturating_sub(1))).into_owned();
                        if m.Severity == D3D12_MESSAGE_SEVERITY_ERROR || m.Severity == D3D12_MESSAGE_SEVERITY_CORRUPTION {
                            if text.contains("is invalid for use as a root shader resource") {
                                of_the_rule += 1;
                            } else {
                                others.push(text.clone());
                            }
                        }
                        println!("  debug layer ({:?}): {text}", m.Severity);
                    }
                }
                println!(
                    "{}: {of_the_rule} errors of the rule, {} other errors; the pass read {got:#x} (copied {value:#x})",
                    if moved_back { "the destination moved back to the common state behind the copy" } else { "as recorded before (a wait only)" },
                    others.len()
                );
                results.push((of_the_rule, others.len(), got, value));
            }
            {
                let to = buffer(D3D12_HEAP_TYPE_DEFAULT, shaders_write, D3D12_RESOURCE_STATE_COMMON);
                let between = buffer(D3D12_HEAP_TYPE_DEFAULT, shaders_write, D3D12_RESOURCE_STATE_COMMON);
                let out = buffer(D3D12_HEAP_TYPE_DEFAULT, shaders_write, D3D12_RESOURCE_STATE_COMMON);
                let value = 0x3333_3333u32;
                up.cast::<u32>().write_volatile(value);
                allocator.Reset().expect("the allocator resets");
                list.Reset(&allocator, None).expect("the list resets");
                list.CopyBufferRegion(&to, 0, &upload, 0, 256);
                run(&list);
                info.ClearStoredMessages();
                allocator.Reset().expect("the allocator resets");
                list.Reset(&allocator, None).expect("the list resets");
                list.CopyBufferRegion(&between, 0, &to, 0, 256);
                list.ResourceBarrier(&[
                    super::transition(&between, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE),
                    super::transition(&to, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                ]);
                wait(&list);
                list.CopyBufferRegion(&to, 4096, &between, 0, 256);
                list.ResourceBarrier(&[super::transition(&to, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON)]);
                wait(&list);
                list.SetComputeRootSignature(&root);
                list.SetPipelineState(&pso);
                list.SetComputeRootShaderResourceView(0, to.GetGPUVirtualAddress() + 4096);
                list.SetComputeRootUnorderedAccessView(1, out.GetGPUVirtualAddress());
                list.Dispatch(1, 1, 1);
                run(&list);
                allocator.Reset().expect("the allocator resets");
                list.Reset(&allocator, None).expect("the list resets");
                list.CopyBufferRegion(&back, 0, &out, 0, 4);
                run(&list);
                let got = seen.cast::<u32>().read_volatile();
                let mut errors = 0;
                for i in 0..info.GetNumStoredMessages() {
                    let mut len = 0;
                    let _ = info.GetMessage(i, None, &mut len);
                    let mut bytes = vec![0u8; len];
                    let message = bytes.as_mut_ptr().cast::<D3D12_MESSAGE>();
                    if info.GetMessage(i, Some(message), &mut len).is_ok() {
                        let m = &*message;
                        let text = String::from_utf8_lossy(std::slice::from_raw_parts(m.pDescription, m.DescriptionByteLength.saturating_sub(1))).into_owned();
                        if m.Severity == D3D12_MESSAGE_SEVERITY_ERROR || m.Severity == D3D12_MESSAGE_SEVERITY_CORRUPTION {
                            errors += 1;
                        }
                        println!("  debug layer ({:?}): {text}", m.Severity);
                    }
                }
                println!("a copy inside one buffer, moved back: {errors} errors; the pass read {got:#x} (copied {value:#x})");
                assert_eq!(errors, 0, "errors for a copy inside one buffer");
                assert_eq!(got, value, "the pass did not read what the copy inside the buffer put");
            }
            device.GetDeviceRemovedReason().expect("the device stands");
            assert!(results[0].0 >= 1, "the debug layer did not report the copy destination read as a shader resource");
            assert_eq!((results[1].0, results[1].1), (0, 0), "errors with the destination moved back");
            assert_eq!(results[1].2, results[1].3, "the pass did not read what the copy put");
        }
    }
}
