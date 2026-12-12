//! Host memory for the textures the title fills, and for their staging
//! buffers, cut from blocks made once.
//!
//! Each such texture had an allocation of its own and its staging buffer
//! another. On an RX 7900 XTX an allocation takes about 310 microseconds
//! whatever its size, on one thread (`texture::allocation_costs`), and a
//! texture cut from a block 6: the pass that makes the textures shaders
//! pick by index (`draw.rs` `heap_textures`) got through 350-500 of the
//! 24,000 queued when the world loads in each of its 250 ms turns, some
//! forty seconds of a world without its textures.
//! `VIbe_TEXTURE_POOL=0` makes every one an allocation of its own again.
//!
//! A piece given back is used again only two seconds later (nothing the card
//! was told before that is still running: Windows resets a card that takes
//! that long over one submission), and by then no list names it (the owners' rule, as for allocations of their own): a
//! texture's piece comes back when the last reference to the host texture
//! goes (an object of ours the texture holds says so), a staging buffer's
//! when the last list that recorded its copy is reset.
//!
//! A block goes back to the system only once nothing is in it. Letting idle
//! textures go by age alone seldom empties one: in the 2026-12-05 run the
//! blocks held 2.4 GB free between their textures for five hours while the
//! card's use stood at 12.0 GB of a budget of 11.2 GB. So while the card's
//! use is over the textures' line and the blocks hold more than a little
//! free, the emptiest are emptied ([`Pool::steer`]): no piece is cut from
//! them while another block can be had, the sweep lets their idle textures
//! go first (`crate::resource::let_go_idle`, by [`draining`]), and each goes
//! back once empty, whatever the spare count.
//!
//! Idle textures alone seldom empty one either: in two runs of 5 December
//! 2026 (23 and 18 minutes) 2 blocks of 83 to 95 were given back, and 223
//! were left alone after a minute, the textures still shown keeping them.
//! So the sweep moves those too, up to [`move_bytes`] a second, the
//! emptiest blocks first ([`to_move`]): their host copies are made again
//! from title memory in another block, and the slots that show them show
//! the old copy until the new one's upload has run.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// Bytes of a block; pieces of more than half of one are not pooled (with
/// blocks made ahead, [`ahead`]: of more than one).
const BLOCK: u64 = 64 << 20;
/// Blocks with nothing in them that are kept.
const SPARE: usize = 2;
/// The same while the card has room ([`room`]): 4 GiB of them.
const SPARE_KEPT: usize = 64;
/// The same of blocks of staging buffers, which are the PC's memory: run
/// crash-1 held 5.2 GB of them.
const STAGING_KEPT: usize = 8;
/// How many are kept now.
static SPARES: AtomicUsize = AtomicUsize::new(SPARE);
/// Milliseconds a block is emptied for before it is left alone: textures
/// that never go idle (a slot shows them) keep it from emptying.
const GIVE_UP_MS: u64 = 60_000;
/// Milliseconds such a block is not chosen again.
const LEAVE_MS: u64 = 300_000;

/// Sets how many empty blocks stay, by the card's memory (budget and use):
/// [`SPARE_KEPT`] below 85 % ([`crate::host::keep_freed`]), else [`SPARE`].
/// Asked once a second.
pub(crate) fn room(memory: Option<[u64; 4]>) {
    let pressure = crate::residency::pressured();
    let limit = spares(memory, crate::host::keep_freed() && !pressure);
    SPARES.store(limit, Ordering::Relaxed);
    let tick = now();
    // A full pool can become idle while another subsystem needs the VRAM.
    // A busy allocator observes the new limit on its next allocation or tick.
    let mut told = Vec::new();
    if let Ok(mut pool) = TEXTURES.try_lock() {
        pool.reclaim(tick, limit, true);
        if let Some([budget, used, ..]) = memory {
            pool.steer(tick, budget, used, crate::resource::room_line(budget));
        }
        if cold_on() {
            told = pool.cold(tick);
        }
    }
    tell_cold(told);
    if let Ok(mut pool) = STAGING.try_lock() {
        let staging_limit = if crate::residency::critical_commit() {
            0
        } else if pressure {
            1
        } else {
            limit
        };
        pool.reclaim(tick, staging_limit, true);
    }
}

fn spares(memory: Option<[u64; 4]>, keep: bool) -> usize {
    match memory {
        Some([budget, used, ..]) if keep && u128::from(used) * 100 < u128::from(budget) * 85 => SPARE_KEPT,
        Some([budget, used, ..]) if budget > 0 && u128::from(used) * 100 >= u128::from(budget) * 90 => 0,
        _ => SPARE,
    }
}

/// How many bytes of the blocks' free room to empty blocks of
/// ([`Pool::steer`]), by the card's budget and use (`used`, with that room)
/// and the textures' line (`line`): the room past an allowance (four
/// blocks, or a thirty-second of the budget) while the use is over the
/// line. `None`: empty none (the use well under the line, or little room
/// left); `Some(0)`: go on with those being emptied.
fn drain_for(budget: u64, used: u64, line: u64, free: u64) -> Option<u64> {
    let allowance = (4 * BLOCK).max(budget / 32);
    if budget == 0 || used + 2 * BLOCK < line || free <= allowance / 2 {
        None
    } else if used > line && free > allowance {
        Some(free - allowance)
    } else {
        Some(0)
    }
}

fn refill_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_POOL_REFILL").is_none_or(|v| v != "0"))
}

/// Blocks being emptied that took a piece rather than a block being made
/// ([`Pool::refill`]), since the start.
static REFILLED: AtomicU64 = AtomicU64::new(0);

fn pack_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_POOL_PACK").is_none_or(|v| v != "0"))
}

/// Milliseconds until a piece given back is used again. (It was three
/// frames, a tenth of a second while the title shows a loading screen at 30
/// a second, with up to 18 submissions in the air.)
const REST: u64 = 2500;

fn now() -> u64 {
    crate::host::now_ms()
}

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_TEXTURE_POOL").is_none_or(|v| v != "0"))
}

/// How many blocks of textures are made ahead, so that one has been there
/// for a while when its first piece is taken (`VIbe_RIPE_BLOCKS`, 12;
/// 0: none, and new blocks are used at once, as before).
///
/// A page fault of lists already on the card, in a texture made the same
/// tenth of a second as the first piece of a block made for it, lost the
/// device in runs n08 and n11 (2026-11-25): the title gives a slot that
/// those lists read by index a new texture. Why the card does not have the
/// new block's addresses yet is not known (n11 waited for `MakeResident`;
/// `indirect::tests::new_blocks_under_readers` never loses it). A block that
/// every submission begun before its making has left behind ([`Ripe`]) has
/// no such lists: pieces are cut from those first.
fn ahead() -> usize {
    static AHEAD: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *AHEAD.get_or_init(|| std::env::var("VIbe_RIPE_BLOCKS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(12))
}

/// Submissions begun and finished ([`crate::host::submissions`]), and how
/// many blocks to make ahead (0: every block is ripe at once).
#[derive(Clone, Copy)]
struct Ripe {
    started: u64,
    finished: u64,
    ahead: usize,
}

impl Ripe {
    const ALL: Ripe = Ripe { started: 0, finished: 0, ahead: 0 };

    fn now() -> Ripe {
        let (started, finished) = crate::host::submissions();
        // Not more than are kept ([`room`]): they would go and be made again.
        Ripe { started, finished, ahead: ahead().min(SPARES.load(Ordering::Relaxed)) }
    }

    fn is<B>(self, block: &Block<B>) -> bool {
        self.ahead == 0 || block.made <= self.finished
    }
}

/// Pieces cut from blocks that were not ripe, for want of a ripe one.
static UNRIPE: AtomicU64 = AtomicU64::new(0);

struct Ranges {
    map: BTreeMap<u64, u64>,
    free_bytes: u64,
}

impl Ranges {
    fn new(size: u64) -> Ranges {
        Ranges { map: BTreeMap::from([(0, size)]), free_bytes: size }
    }

    fn take(&mut self, len: u64, align: u64) -> Option<u64> {
        let (start, size, at) = self.map.iter().find_map(|(&start, &size)| {
            let at = start.next_multiple_of(align);
            (at + len <= start + size).then_some((start, size, at))
        })?;
        self.take_from(start, size, at, len);
        Some(at)
    }

    fn take_best(&mut self, len: u64, align: u64) -> Option<u64> {
        if self.free_bytes < len {
            return None;
        }
        let mut best: Option<(u64, u64, u64)> = None;
        for (&start, &size) in &self.map {
            if size < len {
                continue;
            }
            let at = start.next_multiple_of(align);
            if at + len <= start + size && best.is_none_or(|b| size < b.1) {
                best = Some((start, size, at));
                if size == len {
                    break;
                }
            }
        }
        let (start, size, at) = best?;
        self.take_from(start, size, at, len);
        Some(at)
    }

    fn take_from(&mut self, start: u64, size: u64, at: u64, len: u64) {
        self.map.remove(&start);
        if at > start {
            self.map.insert(start, at - start);
        }
        if at + len < start + size {
            self.map.insert(at + len, start + size - at - len);
        }
        self.free_bytes -= len;
    }

    fn give(&mut self, mut start: u64, mut len: u64) {
        self.free_bytes += len;
        if let Some((&before, &size)) = self.map.range(..start).next_back()
            && before + size == start
        {
            self.map.remove(&before);
            (start, len) = (before, len + size);
        }
        if let Some(size) = self.map.remove(&(start + len)) {
            len += size;
        }
        self.map.insert(start, len);
    }

    fn whole(&self, size: u64) -> bool {
        self.map.get(&0) == Some(&size)
    }
}

/// A part of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    block: usize,
    start: u64,
    len: u64,
}

struct Block<B> {
    memory: B,
    free: Ranges,
    /// The end of the highest piece ever taken: above it the memory is as
    /// it was made (zeros).
    used_to: u64,
    /// The newest submission begun when it was made ([`Ripe`]).
    made: u64,
    /// When that was (ms).
    #[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
    since: u64,
    /// Bytes of the pieces cut from it and not given back.
    taken: u64,
    /// Since when it is being emptied (ms; [`Pool::steer`]).
    draining: Option<u64>,
    /// Until when it is not chosen to be emptied again (ms).
    left_until: u64,
    /// Told to the system at low residency priority as cold ([`Pool::cold`]).
    low: bool,
    /// Made for textures nothing asked for in a while ([`cool_on`]): only
    /// such textures are cut from it, and it is low from the start.
    class_cold: bool,
}

struct Pool<B> {
    /// `None`: a block let go, its place to be used again.
    blocks: Vec<Option<Block<B>>>,
    /// Pieces given back, and when each may be used again.
    resting: VecDeque<(u64, Piece)>,
    /// The empty blocks it was last told to keep, and the most it keeps.
    spare: usize,
    most: usize,
    retry_growth_at: u64,
    /// Blocks given back once emptied, and blocks left alone after
    /// [`GIVE_UP_MS`], since the start.
    given_back: u64,
    gave_up: u64,
    /// Whether the card's use was over the textures' line at the last
    /// [`Pool::steer`] ([`Pool::refill`]).
    over: bool,
    /// Whether its blocks' classes are noted in [`COLD_CLASS`] (the
    /// textures' pool alone: the staging pool numbers its blocks apart).
    marks_classes: bool,
}

impl<B: Clone> Pool<B> {
    const fn new(most: usize) -> Pool<B> {
        Pool {
            blocks: Vec::new(),
            resting: VecDeque::new(),
            spare: 0,
            most,
            retry_growth_at: 0,
            given_back: 0,
            gave_up: 0,
            over: false,
            marks_classes: false,
        }
    }

    /// The same, noting its blocks' classes in [`COLD_CLASS`].
    const fn marking_classes(mut self) -> Pool<B> {
        self.marks_classes = true;
        self
    }

    /// A piece of `len` bytes and the memory it lies in, and whether that
    /// part was ever used before; `make` makes a block when none has room.
    fn take(&mut self, len: u64, align: u64, now: u64, make: impl FnMut() -> Option<B>) -> Option<(Piece, B, bool)> {
        self.take_ripe(len, align, now, Ripe::ALL, false, make)
    }

    /// The same from a block that is ripe, if one has room; `make` makes one
    /// ahead too, when few are empty.
    fn take_ripe(
        &mut self,
        len: u64,
        align: u64,
        now: u64,
        ripe: Ripe,
        cool: bool,
        mut make: impl FnMut() -> Option<B>,
    ) -> Option<(Piece, B, bool)> {
        // With blocks made ahead, what would be an allocation of its own (and
        // new when the card first reads it) lies in one of those too.
        if len == 0 || len > if ripe.ahead > 0 { BLOCK } else { BLOCK / 2 } {
            return None;
        }
        self.rested(now);
        // (None from a block being emptied while another can be had.)
        let mut found = None;
        if pack_on() {
            let mut order: Vec<(u64, usize)> = self
                .blocks
                .iter()
                .enumerate()
                .filter_map(|(i, b)| {
                    let b = b.as_ref()?;
                    (ripe.is(b) && b.draining.is_none() && b.class_cold == cool && b.free.free_bytes >= len)
                        .then_some((b.free.free_bytes, i))
                })
                .collect();
            order.sort_unstable();
            for (_, i) in order {
                if let Some(block) = self.blocks[i].as_mut()
                    && let Some(start) = block.free.take_best(len, align)
                {
                    found = Some((i, start));
                    break;
                }
            }
        } else {
            for (i, block) in self.blocks.iter_mut().enumerate() {
                if let Some(block) = block
                    && ripe.is(block)
                    && block.draining.is_none()
                    && block.class_cold == cool
                    && let Some(start) = block.free.take(len, align)
                {
                    found = Some((i, start));
                    break;
                }
            }
        }
        if found.is_none() && ripe.ahead > 0 {
            // The one that has been there the longest.
            let mut unripe: Vec<(u64, usize)> = self
                .blocks
                .iter()
                .enumerate()
                .filter_map(|(i, b)| {
                    let b = b.as_ref()?;
                    (b.draining.is_none() && b.class_cold == cool).then_some((b.made, i))
                })
                .collect();
            unripe.sort_unstable();
            found = unripe.into_iter().find_map(|(_, i)| Some((i, self.blocks[i].as_mut()?.free.take(len, align)?)));
        }
        // A failed 64 MiB block must not trigger another driver call for each
        // small texture. Existing free ranges remain usable during backoff.
        let (i, start) = match found {
            Some(found) => found,
            None => match self.refill(len, align, now, ripe, cool) {
                Some(found) => found,
                None => match self.grow(now, &mut make) {
                    Some(memory) => {
                        let i = self.add_class(memory, ripe.started, cool);
                        (i, self.blocks[i].as_mut()?.free.take(len, align)?)
                    }
                    // None can be made: a block being emptied serves rather than none.
                    None => self.blocks.iter_mut().enumerate().find_map(|(i, b)| {
                        let b = b.as_mut().filter(|b| b.draining.is_some())?;
                        Some((i, b.free.take(len, align)?))
                    })?,
                },
            },
        };
        if ripe.ahead > 0 {
            if !ripe.is(self.blocks[i].as_ref()?) {
                let n = UNRIPE.fetch_add(1, Ordering::Relaxed) + 1;
                if n.is_power_of_two() {
                    tracing::info!("textures cut from blocks made while lists ran that still run: {n}");
                }
            }
            let empty = self
                .blocks
                .iter()
                .flatten()
                .filter(|b| b.draining.is_none() && !b.class_cold && b.free.whole(BLOCK))
                .count();
            if empty < ripe.ahead
                && let Some(memory) = self.grow(now, &mut make)
            {
                self.add(memory, ripe.started);
            }
        }
        let block = self.blocks[i].as_mut()?;
        let again = start < block.used_to;
        block.used_to = block.used_to.max(start + len);
        block.taken += len;
        Some((Piece { block: i, start, len }, block.memory.clone(), again))
    }

    /// While the card's use is over the textures' line ([`Pool::steer`]), a
    /// piece no other block has room for is cut from a block being emptied
    /// rather than from a new block: from the fullest that has room, which
    /// is then left alone for [`LEAVE_MS`] (`VIbe_POOL_REFILL`, on; `0`: a
    /// new block is made, as before).
    ///
    /// A new block adds 64 MiB to a card already over its budget while the
    /// room in the blocks being emptied waits. In the baseline run of 8
    /// December 6 blocks were made in the 10 s in which 23 began to be
    /// emptied with 1,099 MB free in them, and 3 in those of the drain
    /// before; of the 59 blocks emptied in that run 27 never emptied.
    fn refill(&mut self, len: u64, align: u64, now: u64, ripe: Ripe, cool: bool) -> Option<(usize, u64)> {
        if !self.over || !refill_on() {
            return None;
        }
        let mut order: Vec<(u64, usize)> = self
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let b = b.as_ref()?;
                (ripe.is(b) && b.draining.is_some() && b.class_cold == cool && b.free.free_bytes >= len)
                    .then_some((b.free.free_bytes, i))
            })
            .collect();
        order.sort_unstable();
        for (_, i) in order {
            let block = self.blocks[i].as_mut()?;
            if let Some(start) = block.free.take_best(len, align) {
                block.draining = None;
                block.left_until = now + LEAVE_MS;
                let n = REFILLED.fetch_add(1, Ordering::Relaxed) + 1;
                if n.is_power_of_two() {
                    tracing::info!(
                        "texture blocks being emptied that took a new texture rather than a new block being made, the card over \
                         the textures' line (VIbe_POOL_REFILL=0: none): {n} so far"
                    );
                }
                return Some((i, start));
            }
        }
        None
    }

    fn grow(&mut self, now: u64, make: &mut impl FnMut() -> Option<B>) -> Option<B> {
        if now < self.retry_growth_at {
            return None;
        }
        let block = make();
        if block.is_none() {
            self.retry_growth_at = now.saturating_add(500);
        }
        block
    }

    fn add(&mut self, memory: B, made: u64) -> usize {
        self.add_class(memory, made, false)
    }

    /// [`Pool::add`] of a block for cold textures or not ([`Block::class_cold`]).
    fn add_class(&mut self, memory: B, made: u64, cool: bool) -> usize {
        let i = match self.blocks.iter().position(Option::is_none) {
            Some(i) => i,
            None => {
                self.blocks.push(None);
                self.blocks.len() - 1
            }
        };
        self.blocks[i] = Some(Block {
            memory,
            free: Ranges::new(BLOCK),
            used_to: 0,
            made,
            since: crate::host::now_ms(),
            taken: 0,
            draining: None,
            left_until: 0,
            low: false,
            class_cold: cool,
        });
        if self.marks_classes
            && let Some(c) = COLD_CLASS.get(i)
        {
            c.store(cool, Ordering::Relaxed);
        }
        i
    }

    fn give(&mut self, piece: Piece, now: u64) {
        if let Some(block) = self.blocks[piece.block].as_mut() {
            block.taken = block.taken.saturating_sub(piece.len);
        }
        self.resting.push_back((now + REST, piece));
    }

    /// Makes the pieces that rested long enough free, and lets go of empty
    /// blocks past [`SPARE`].
    fn rested(&mut self, now: u64) {
        self.reclaim(now, SPARES.load(Ordering::Relaxed), false);
    }

    fn reclaim(&mut self, now: u64, limit: usize, sweep: bool) {
        let mut any = false;
        while let Some(&(ready, piece)) = self.resting.front()
            && ready <= now
        {
            self.resting.pop_front();
            if let Some(block) = self.blocks[piece.block].as_mut() {
                block.free.give(piece.start, piece.len);
                any |= block.free.whole(BLOCK);
            }
        }
        // (Without a piece given back too, once there is less room.)
        let most = limit.min(self.most);
        let previous = std::mem::replace(&mut self.spare, most);
        if sweep || any || most < previous {
            let mut spare = 0;
            for block in &mut self.blocks {
                let Some(b) = block.as_ref() else { continue };
                if !b.free.whole(BLOCK) {
                    continue;
                }
                if b.draining.is_some() {
                    // Emptied: back to the system, whatever is kept.
                    *block = None;
                    self.given_back += 1;
                } else {
                    spare += 1;
                    if spare > most {
                        *block = None;
                    }
                }
            }
        }
    }

    fn blocks(&self) -> usize {
        self.blocks.iter().flatten().count()
    }

    /// Once a second ([`room`]), with the card's budget, its use and the
    /// textures' line: which blocks are emptied ([`drain_for`]). A block
    /// being emptied for [`GIVE_UP_MS`] is left alone for [`LEAVE_MS`].
    fn steer(&mut self, now: u64, budget: u64, used: u64, line: u64) {
        self.over = budget > 0 && used > line;
        for b in self.blocks.iter_mut().flatten() {
            if b.draining.is_some_and(|since| now >= since + GIVE_UP_MS) {
                b.draining = None;
                b.left_until = now + LEAVE_MS;
                self.gave_up += 1;
            }
        }
        let free = self.blocks.iter().flatten().map(|b| BLOCK.saturating_sub(b.taken)).sum();
        match drain_for(budget, used, line, free) {
            None => {
                for b in self.blocks.iter_mut().flatten() {
                    b.draining = None;
                }
            }
            Some(excess) => self.plan_drain(now, excess),
        }
    }

    /// Chooses blocks to empty until those being emptied hold `excess`
    /// bytes free: the least used first, of those used under three quarters
    /// and not empty (spare blocks go by [`Pool::reclaim`]), never more
    /// than half of the blocks.
    fn plan_drain(&mut self, now: u64, excess: u64) {
        let live = self.blocks();
        let (mut draining, mut covered) = (0, 0);
        for b in self.blocks.iter().flatten().filter(|b| b.draining.is_some()) {
            draining += 1;
            covered += BLOCK.saturating_sub(b.taken);
        }
        let mut order: Vec<(u64, usize)> = self
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let b = b.as_ref()?;
                (b.draining.is_none() && b.left_until <= now && b.taken > 0 && b.taken <= BLOCK / 4 * 3)
                    .then_some((b.taken, i))
            })
            .collect();
        order.sort_unstable();
        for (taken, i) in order {
            if covered >= excess || 2 * (draining + 1) > live {
                break;
            }
            if let Some(b) = self.blocks[i].as_mut() {
                b.draining = Some(now);
                draining += 1;
                covered += BLOCK - taken;
            }
        }
    }
}

/// How long nothing cut from a block was asked for before the block is cold
/// ([`Pool::cold`]): as long as before a host copy is let go as idle.
const COLD_MS: u64 = 30_000;
const COLD_FRAMES: u64 = 60;
/// Block numbers [`ASKED`] has a stamp for: 64 GiB of blocks.
const STAMPED: usize = 1024;

/// When a texture cut from each block was last asked for
/// (`crate::host::moment`), by block number ([`asked`]). A number used
/// again keeps the last block's stamp: such a block goes cold later, never
/// sooner (a block is cold only [`COLD_MS`] after it was made).
static ASKED: [AtomicU64; STAMPED] = [const { AtomicU64::new(0) }; STAMPED];

/// Which block numbers are blocks for cold textures ([`Block::class_cold`]),
/// for the sweep: set as a block is made in a place.
static COLD_CLASS: [std::sync::atomic::AtomicBool; STAMPED] =
    [const { std::sync::atomic::AtomicBool::new(false) }; STAMPED];

/// Whether textures nothing asked for in a while are moved into blocks of
/// their own, told to the system as the first to move out of the card's
/// memory (`VIbe_COOL_TEXTURES=1`; off by default).
///
/// Cold blocks alone did not do it: in the run of 15:12 on 11 December
/// 15,418 host copies (1,224 MB) held by slots alone were not asked for in
/// 30 s, yet 2 blocks of 57 (1 MB of textures) were cold. Idle textures lay
/// among the ones drawn, so no block was idle, and over the budget the
/// system could not tell what it moved out from what was drawn: a binding
/// took 17-19 us under the budget and 20-25 us over it. A texture moved is
/// made again from title memory, its slots showing the old copy until the
/// new one's upload has run (as for a block being emptied), so what is drawn
/// does not change; one in a cold block that moved out is read from the
/// PC's memory, slower, never wrong.
///
/// Measured once, and worse (the diagnostics runs of 16:51 and 16:33 on 11
/// December): 4.4 GB moved in ten minutes, yet the blocks told low held 1-76
/// MB. Most textures moved were ones the sweep lets go once idle over the
/// line, so they were made again only to go; and each texture moved in kept
/// its block from going cold. The room between textures in blocks rose to
/// 1.3-1.4 GB (0.55-0.68 before), and the card stood over its budget in 66
/// of 68 looks against 34 of 48. Off unless asked for.
pub(crate) fn cool_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| cold_on() && std::env::var_os("VIbe_COOL_TEXTURES").is_some_and(|v| v == "1"))
}

/// Whether block `block` is one for cold textures.
pub(crate) fn in_cold_class(block: u32) -> bool {
    COLD_CLASS.get(block as usize).is_some_and(|c| c.load(Ordering::Relaxed))
}

thread_local! {
    /// The texture [`texture`] makes now goes to a block for cold ones.
    static COOL_NEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `make` with the textures it makes from blocks going to blocks for
/// cold textures, or not.
pub(crate) fn placing_cool<T>(cool: bool, make: impl FnOnce() -> T) -> T {
    let before = COOL_NEXT.with(|c| c.replace(cool && cool_on()));
    let made = make();
    COOL_NEXT.with(|c| c.set(before));
    made
}

/// Cold blocks now and the bytes taken in them; since the start, the
/// priorities told to the system and those it would not take.
static COLD: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static COLD_LOGGED: AtomicU64 = AtomicU64::new(0);

/// Whether blocks nothing was asked of lately are told to the system as the
/// first to move out of the card's memory (`VIbe_COLD_BLOCKS=0`: none is,
/// as before). Off with every residency priority (`VIbe_RESIDENCY_PRIORITY=0`)
/// and when all blocks are low already (`VIbe_TEXTURES_LOW=1`).
///
/// Over its budget the card is slower (24 % in the run of 9 hours) and the
/// system moves out what it likes; the blocks all stand at the same
/// priority, the lowest of ours, so it cannot tell a block on screen from
/// one nothing asked of for minutes. A cold block stays readable: only
/// what moved out is read from the PC's memory, slower. Asked is not read
/// (a slot can show a texture nothing asks for), so some cold blocks are
/// on screen.
fn cold_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let var = std::env::var_os;
        var("VIbe_COLD_BLOCKS").is_none_or(|v| v != "0")
            && var("VIbe_RESIDENCY_PRIORITY").is_none_or(|v| v != "0")
            && var("VIbe_TEXTURES_LOW").is_none_or(|v| v != "1")
    })
}

/// The block a texture was cut from (`u32::MAX`: none), asked once as its
/// host copy is made.
pub(crate) fn block_of(texture: &ID3D12Resource) -> u32 {
    let placed = PLACED.lock().unwrap_or_else(|e| e.into_inner());
    placed.get(&(texture.as_raw() as usize)).map_or(u32::MAX, |&b| b as u32)
}

/// A texture cut from `block` was asked for at `moment`.
pub(crate) fn asked(block: u32, moment: u64) {
    if let Some(stamp) = ASKED.get(block as usize) {
        stamp.fetch_max(moment, Ordering::Relaxed);
    }
}

impl Pool<ID3D12Heap> {
    /// Once a second ([`room`]): the blocks that went cold, nothing cut from
    /// them asked for in [`COLD_MS`] and [`COLD_FRAMES`], or warm again, each
    /// with whether it is cold now, for [`tell_cold`].
    fn cold(&mut self, now: u64) -> Vec<(ID3D12Heap, bool)> {
        let (mut n, mut bytes) = (0, 0);
        let mut changed = Vec::new();
        for (i, b) in self.blocks.iter_mut().enumerate() {
            let (Some(b), Some(stamp)) = (b.as_mut(), ASKED.get(i)) else { continue };
            let cold = (b.class_cold || now.saturating_sub(b.since) >= COLD_MS)
                && crate::host::long_ago(stamp.load(Ordering::Relaxed), COLD_MS, COLD_FRAMES);
            if cold {
                n += 1;
                bytes += b.taken;
            }
            if cold != b.low {
                b.low = cold;
                changed.push((b.memory.clone(), cold));
            }
        }
        COLD[0].store(n, Ordering::Relaxed);
        COLD[1].store(bytes, Ordering::Relaxed);
        changed
    }
}

/// Tells the system the blocks [`Pool::cold`] found changed: low residency
/// priority for a cold one, normal (as made) for one asked of again. Only
/// the order of what moves out changes. A line every five seconds says
/// how many are cold.
fn tell_cold(told: Vec<(ID3D12Heap, bool)>) {
    if !told.is_empty()
        && let Some(host) = crate::host::host()
        && let Ok(device) = host.device.cast::<ID3D12Device1>()
    {
        for (heap, cold) in told {
            let priority = if cold { D3D12_RESIDENCY_PRIORITY_LOW } else { D3D12_RESIDENCY_PRIORITY_NORMAL };
            let set = heap.cast::<ID3D12Pageable>().and_then(|pageable| {
                // SAFETY: one live heap of the device's and one priority.
                unsafe { device.SetResidencyPriority(1, &Some(pageable), &priority) }
            });
            COLD[2 + usize::from(set.is_err())].fetch_add(1, Ordering::Relaxed);
        }
    }
    let now = now();
    if COLD[2].load(Ordering::Relaxed) + COLD[3].load(Ordering::Relaxed) > 0
        && now >= COLD_LOGGED.load(Ordering::Relaxed) + 5_000
    {
        COLD_LOGGED.store(now, Ordering::Relaxed);
        tracing::info!(
            "cold texture blocks, nothing cut from them asked for in 30 s (VIbe_COLD_BLOCKS): {} at low residency priority, {} MB of textures in them; since the start {} priorities told, {} the system would not take",
            COLD[0].load(Ordering::Relaxed),
            COLD[1].load(Ordering::Relaxed) >> 20,
            COLD[2].load(Ordering::Relaxed),
            COLD[3].load(Ordering::Relaxed)
        );
    }
}

/// A mapped upload buffer's memory.
#[derive(Clone)]
struct Upload(ID3D12Resource, *mut u8);
// SAFETY: the mapping is written by the owners of its pieces, each its own.
unsafe impl Send for Upload {}

static TEXTURES: Mutex<Pool<ID3D12Heap>> = Mutex::new(Pool::new(SPARE_KEPT).marking_classes());
static STAGING: Mutex<Pool<Upload>> = Mutex::new(Pool::new(STAGING_KEPT));

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Bytes of the pieces textures hold now.
static HELD: AtomicU64 = AtomicU64::new(0);

/// Bytes of the texture blocks no texture holds: the card's memory in use
/// by us that new textures take first.
pub(crate) fn texture_room() -> u64 {
    (lock(&TEXTURES).blocks() as u64 * BLOCK).saturating_sub(HELD.load(Ordering::Relaxed))
}

/// The block each texture cut from one lies in, by the texture's address
/// (`as_raw`), while it lives: for [`draining`]. (A block goes only once
/// empty, so its number stays its own while a texture lies in it.)
static PLACED: std::sync::LazyLock<Mutex<HashMap<usize, usize>>> = std::sync::LazyLock::new(Default::default);

/// Textures the sweep let go of to empty blocks, since the start.
static LET_GO: AtomicU64 = AtomicU64::new(0);

/// Textures the sweep moved out of blocks being emptied, and their bytes,
/// since the start.
static MOVED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The textures in blocks being emptied, by address (`as_raw`), each with
/// the bytes taken in its block and the block: for the sweep to let go of
/// or move first (`crate::resource::let_go_idle`); `None` while no block is.
pub(crate) fn draining() -> Option<HashMap<usize, (u64, usize)>> {
    let blocks: Vec<Option<u64>> = {
        let pool = lock(&TEXTURES);
        let blocks: Vec<Option<u64>> = pool
            .blocks
            .iter()
            .map(|b| b.as_ref().filter(|b| b.draining.is_some()).map(|b| b.taken))
            .collect();
        if blocks.iter().all(Option::is_none) {
            return None;
        }
        blocks
    };
    let placed = PLACED.lock().unwrap_or_else(|e| e.into_inner());
    Some(
        placed
            .iter()
            .filter_map(|(&raw, &block)| Some((raw, (blocks.get(block).copied().flatten()?, block))))
            .collect(),
    )
}

/// Counts `n` textures the sweep let go of to empty blocks.
pub(crate) fn let_go_to_empty(n: u64) {
    LET_GO.fetch_add(n, Ordering::Relaxed);
}

/// Counts `n` textures of `bytes` the sweep moved out of blocks being
/// emptied.
pub(crate) fn moved_to_empty(n: u64, bytes: u64) {
    MOVED[0].fetch_add(n, Ordering::Relaxed);
    MOVED[1].fetch_add(bytes, Ordering::Relaxed);
}

/// Bytes of host copies the sweep moves out of blocks being emptied in a
/// second (`VIbe_POOL_MOVE_MB`, in MB; 0: none, only idle textures are let
/// go, as before). Each is uploaded again from title memory, as a texture
/// that arrives is: 128 MB is a frame's 16 MB at 8 frames a second, and the
/// 30 blocks used under a quarter in those runs held under 480 MB.
pub(crate) fn move_bytes() -> u64 {
    static BYTES: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *BYTES.get_or_init(|| {
        let mb = std::env::var("VIbe_POOL_MOVE_MB").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(128);
        mb.saturating_mul(1 << 20)
    })
}

/// Of textures still in use in blocks being emptied, `(taken, block,
/// bytes, id)` (`taken`: the bytes taken in the block), the ids of those to
/// move now: the emptiest blocks first, each block's together, until
/// `budget` bytes. A block left half done is taken up again at the next
/// sweep, before the others.
pub(crate) fn to_move(mut candidates: Vec<(u64, usize, u64, usize)>, budget: u64) -> Vec<usize> {
    candidates.sort_unstable();
    let mut spent = 0u64;
    let mut chosen = Vec::new();
    for (_, _, bytes, id) in candidates {
        if spent >= budget {
            break;
        }
        spent = spent.saturating_add(bytes);
        chosen.push(id);
    }
    chosen
}

/// For the log: the texture blocks now.
#[derive(Default)]
pub(crate) struct BlocksNow {
    pub(crate) blocks: u64,
    /// Bytes free in those not being emptied, and the same of those being
    /// emptied (not cut from while others can be had) and how many those are.
    pub(crate) free: u64,
    pub(crate) draining: u64,
    pub(crate) draining_free: u64,
    /// Since the start: blocks given back once emptied, blocks left alone
    /// after [`GIVE_UP_MS`], textures let go to empty blocks, and textures
    /// moved out of them and their bytes.
    pub(crate) given_back: u64,
    pub(crate) gave_up: u64,
    pub(crate) let_go: u64,
    pub(crate) moved: u64,
    pub(crate) moved_bytes: u64,
    /// Blocks used under a quarter, under half, under three quarters, and more.
    pub(crate) by_use: [u64; 4],
}

pub(crate) fn blocks_now() -> BlocksNow {
    let pool = lock(&TEXTURES);
    let mut now = BlocksNow {
        given_back: pool.given_back,
        gave_up: pool.gave_up,
        let_go: LET_GO.load(Ordering::Relaxed),
        moved: MOVED[0].load(Ordering::Relaxed),
        moved_bytes: MOVED[1].load(Ordering::Relaxed),
        ..BlocksNow::default()
    };
    for b in pool.blocks.iter().flatten() {
        let free = BLOCK.saturating_sub(b.taken);
        now.blocks += 1;
        if b.draining.is_some() {
            now.draining += 1;
            now.draining_free += free;
        } else {
            now.free += free;
        }
        now.by_use[((b.taken * 4 / BLOCK) as usize).min(3)] += 1;
    }
    now
}

/// For the memory line: blocks of textures and of staging buffers, in MiB.
#[cfg(feature = "diagnostics")]
pub(crate) fn memory() -> [u64; 2] {
    [lock(&TEXTURES).blocks() as u64 * (BLOCK >> 20), lock(&STAGING).blocks() as u64 * (BLOCK >> 20)]
}

/// Part of a block of mapped upload memory, back in the pool when dropped.
pub(crate) struct StagingPiece(Piece);

impl Drop for StagingPiece {
    fn drop(&mut self) {
        lock(&STAGING).give(self.0, now());
    }
}

/// `bytes` of upload memory, all zeros: the buffer it lies in, where in
/// that buffer, and its mapping. `None`: not pooled.
pub(crate) fn staging(host: &crate::host::Host, bytes: u64) -> Option<(StagingPiece, ID3D12Resource, u64, *mut u8)> {
    if !on() {
        return None;
    }
    // Copies from a buffer begin at multiples of 512.
    let bytes = bytes.next_multiple_of(512);
    let (piece, memory, again) = lock(&STAGING).take(bytes, 512, now(), || {
        // Only gate speculative bindless prefetch on staging-pool growth
        // headroom; table-bound textures and decoration bakes are sampled
        // immediately and would otherwise read uninitialized/reused VRAM.
        let speculative = crate::texture::PICKING.get().is_some() && !crate::texture::BAKING.get();
        if speculative && !crate::residency::allow_staging_growth(false) {
            return None;
        }
        let (buffer, data) = host.upload_buffer(BLOCK)?;
        crate::host::name(&buffer, || "staging of textures (a block)".into());
        Some(Upload(buffer, data))
    })?;
    let owned = StagingPiece(piece);
    // SAFETY: the piece lies in the block's mapping.
    let data = unsafe { memory.1.add(piece.start as usize) };
    if again {
        // What is not detiled into it (an unmapped texture) uploads zeros,
        // as from a buffer of its own.
        // SAFETY: the piece is ours alone.
        unsafe { std::ptr::write_bytes(data, 0, bytes as usize) };
    }
    Some((owned, memory.0, piece.start, data))
}

/// An object the host texture holds and releases when it goes: its piece
/// is free then.
#[repr(C)]
struct Reclaim {
    methods: &'static [*const (); 3],
    references: AtomicU32,
    piece: Piece,
    /// The texture's address, its key in [`PLACED`].
    texture: usize,
}

struct Methods([*const (); 3]);
// SAFETY: function addresses only.
unsafe impl Sync for Methods {}

static RECLAIM: Methods = Methods([query as *const (), add_ref as *const (), release as *const ()]);

unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    const E_NOINTERFACE: HRESULT = HRESULT(0x8000_4002_u32 as i32);
    // SAFETY: COM's arguments.
    unsafe {
        if out.is_null() {
            return HRESULT(0x8000_4003_u32 as i32);
        }
        if iid.as_ref().is_some_and(|iid| *iid == IUnknown::IID) {
            add_ref(this);
            *out = this;
            return HRESULT(0);
        }
        *out = std::ptr::null_mut();
    }
    E_NOINTERFACE
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: one of ours, alive while a reference to it is.
    unsafe { (*this.cast::<Reclaim>()).references.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: as above; the last reference frees the box it was made as.
    unsafe {
        let left = (*this.cast::<Reclaim>()).references.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            let gone = Box::from_raw(this.cast::<Reclaim>());
            HELD.fetch_sub(gone.piece.len, Ordering::Relaxed);
            PLACED.lock().unwrap_or_else(|e| e.into_inner()).remove(&gone.texture);
            lock(&TEXTURES).give(gone.piece, now());
        }
        left
    }
}

/// Whether textures of 64 KiB and less are placed at multiples of 4 KiB in
/// their block, where the host allows it (as before; `VIbe_POOL_SMALL=0`:
/// at multiples of 64 KiB, as every other texture).
///
/// Ported from an earlier build, where 64 KiB multiples
/// are the default: the two device losses of the night of 2026-11-25 with
/// the pool in that fork's report (runs steps-ab2 and start-3) faulted in
/// the same kind of texture: 256x256, block-compressed, 7 levels, placed at
/// a 4 KiB multiple that is no 64 KiB one (offsets 0x406000 and 0x3fe6000 of
/// their blocks), never used before, read by the card the moment its slot
/// was made; the descriptor's base of both lies 0xa000 into the piece, on a
/// 64 KiB multiple, and its first level of 32 KiB from there ends 0x2000
/// past the piece. Why the card faulted there is not proven; textures at
/// 64 KiB multiples have none of that, for some memory (at most 60 KiB a
/// small texture).
fn small_placement() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VIbe_POOL_SMALL") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VIbe_POOL_SMALL").is_none_or(|v| v != "0"))
}

/// Diagnostics: whether the card reads a pooled texture inside the piece it
/// was placed in. A block's address is taken as the lowest of its textures'
/// descriptor bases less their pieces' starts (a texture's first level may
/// lie past its piece's start, never before it); a texture whose first level
/// the card would read from past its piece's end is said loudly. (Ported
/// from an earlier build.)
#[cfg(feature = "diagnostics")]
fn where_the_card_reads(heap: &ID3D12Heap, texture: &ID3D12Resource, piece: Piece) {
    static BLOCKS: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());
    static SAID: AtomicU64 = AtomicU64::new(0);
    let Some(base) = crate::book::address(texture) else { return };
    let Some(seen) = base.checked_sub(piece.start) else { return };
    let raw = heap.as_raw() as usize;
    let block = {
        let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        match blocks.iter_mut().find(|b| b.0 == raw) {
            Some(b) => {
                b.1 = b.1.min(seen);
                b.1
            }
            None => {
                if blocks.len() >= 4096 {
                    blocks.remove(0);
                }
                blocks.push((raw, seen));
                seen
            }
        }
    };
    let into = base - block - piece.start;
    // SAFETY: a live texture.
    let desc = unsafe { texture.GetDesc() };
    // The first level's bytes, as a copy would have them.
    let mut level = 0u64;
    if let Some(host) = crate::host::made_host() {
        // SAFETY: plain query of a valid description.
        unsafe { host.device.GetCopyableFootprints(&desc, 0, 1, 0, None, None, None, Some(&raw mut level)) };
    }
    if into + level > piece.len {
        let n = SAID.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 50 || n.is_power_of_two() {
            tracing::error!(
                times = n,
                base = format_args!("{base:#x}"),
                piece_start = format_args!("{:#x}", piece.start),
                piece_len = format_args!("{:#x}", piece.len),
                into = format_args!("{into:#x}"),
                first_level_bytes = format_args!("{level:#x}"),
                width = desc.Width,
                height = desc.Height,
                levels = desc.MipLevels,
                format = desc.Format.0,
                "POOL: the card reads a pooled texture's first level past the end of the piece it was placed in"
            );
        }
    }
    // Every placement offset and where the first level lies, a few of them.
    static SHOWN: AtomicU64 = AtomicU64::new(0);
    if into > 0 && SHOWN.fetch_add(1, Ordering::Relaxed) < 40 {
        tracing::info!(
            into = format_args!("{into:#x}"),
            piece_start = format_args!("{:#x}", piece.start),
            piece_len = format_args!("{:#x}", piece.len),
            width = desc.Width,
            height = desc.Height,
            levels = desc.MipLevels,
            format = desc.Format.0,
            alignment = desc.Alignment,
            "pool: a texture's first level lies past its piece's start"
        );
    }
}

/// Textures made in the last second ([`fresh`]), and when.
static RECENT: Mutex<VecDeque<(usize, u64)>> = Mutex::new(VecDeque::new());

/// Whether `texture` was made in a block in the last second.
pub(crate) fn fresh(texture: &ID3D12Resource) -> bool {
    let raw = texture.as_raw() as usize;
    let since = now().saturating_sub(1000);
    RECENT.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().take_while(|r| r.1 >= since).any(|r| r.0 == raw)
}

fn made_now(texture: &ID3D12Resource) {
    let now = now();
    let raw = texture.as_raw() as usize;
    {
        let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
        while recent.front().is_some_and(|r| r.1 + 1000 < now) {
            recent.pop_front();
        }
        recent.push_back((raw, now));
    }
    if !crate::descriptor::host::show_new_later() {
        return;
    }
    let begun = crate::host::submissions().0;
    NEWEST_BEGUN.fetch_max(begun, Ordering::Relaxed);
    let mut unseen = UNSEEN.lock().unwrap_or_else(|e| e.into_inner());
    let finished = crate::host::submissions().1;
    // Those every submission begun before them has left behind are no
    // one's concern any more (and a raw pointer may come again).
    unseen.retain(|_, b| *b > finished);
    unseen.insert(raw, begun);
}

/// Pooled textures made while submissions begun before them may still run:
/// the submissions begun when each was made (with
/// `crate::descriptor::host::show_new_later` only). Ported from
/// an earlier build.
static UNSEEN: std::sync::LazyLock<Mutex<std::collections::HashMap<usize, u64>>> = std::sync::LazyLock::new(Default::default);
/// The newest of those numbers (nothing to look up once it has finished).
static NEWEST_BEGUN: AtomicU64 = AtomicU64::new(0);

/// Whether a texture was made in a block while a submission begun before
/// it may still run ([`begun_before`]).
fn any_unseen() -> bool {
    NEWEST_BEGUN.load(Ordering::Relaxed) > crate::host::submissions().1
}

/// The submissions begun when `texture` was made in a block, if one of
/// those may still be on the card: lists already sent then must not find it
/// in a slot they read by index (`crate::descriptor::host::show_new_later`).
/// Every device loss with the pool in the report of
/// an earlier build (runs n08, n11, n15, steps-ab2, start-3 and a
/// user's play-1125-2107) was a page fault at the first byte of a texture
/// made that very millisecond, its title slot changed "at once" while lists
/// sent before it read that slot by index.
pub(crate) fn begun_before(texture: &ID3D12Resource) -> Option<u64> {
    if !any_unseen() {
        return None;
    }
    let finished = crate::host::submissions().1;
    let raw = texture.as_raw() as usize;
    let unseen = UNSEEN.lock().unwrap_or_else(|e| e.into_inner());
    unseen.get(&raw).copied().filter(|&begun| begun > finished)
}

/// Makes `texture` give `piece` back when the last reference to it goes;
/// `false`: it never will.
fn give_back_with(texture: &ID3D12Resource, piece: Piece) -> bool {
    const KEY: GUID = GUID::from_u128(0x6f0e2f0c_5a59_4b1e_9a3f_7f4d2c9be713);
    let made = Box::into_raw(Box::new(Reclaim {
        methods: &RECLAIM.0,
        references: AtomicU32::new(1),
        piece,
        texture: texture.as_raw() as usize,
    }));
    // SAFETY: a COM object of ours with one reference, which this takes and
    // drops at the end; the texture takes its own.
    unsafe {
        let object = IUnknown::from_raw(made.cast());
        if texture.SetPrivateDataInterface(&KEY, &object).is_err() {
            // Never given back: the piece stays taken, nothing is reused
            // under a texture that may be alive.
            std::mem::forget(object);
            return false;
        }
    }
    true
}

/// A texture of `desc` (no target, depth or unordered access) in a block;
/// `None`: not pooled, or the host refused.
///
/// # Safety
/// `desc` is a valid description.
pub(crate) unsafe fn texture(
    device: &ID3D12Device,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    if !on() {
        return None;
    }
    // Small textures lie at multiples of 4 KiB where the host allows it
    // (the top mip is 64 KiB at most) and [`small_placement`] says so: 64 KiB
    // each otherwise.
    // SAFETY: the caller's description.
    let mut d = unsafe { *desc };
    d.Alignment = if small_placement() { u64::from(D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT) } else { 0 };
    // SAFETY: plain queries.
    let mut info = unsafe { device.GetResourceAllocationInfo(0, &[d]) };
    if info.SizeInBytes == u64::MAX || info.Alignment != d.Alignment {
        d.Alignment = 0;
        info = unsafe { device.GetResourceAllocationInfo(0, &[d]) };
    }
    if info.SizeInBytes == u64::MAX {
        return None;
    }
    let cool = COOL_NEXT.with(std::cell::Cell::get);
    #[cfg_attr(not(feature = "diagnostics"), allow(unused_variables))]
    let (piece, heap, again) = lock(&TEXTURES).take_ripe(info.SizeInBytes, info.Alignment.max(1), now(), Ripe::now(), cool, || {
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: BLOCK,
            Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES | crate::host::not_resident(),
        };
        let mut heap: Option<ID3D12Heap> = None;
        // SAFETY: plain creation.
        if let Err(e) = unsafe { device.CreateHeap(&desc, &mut heap) } {
            crate::residency::allocation_error(&e);
            tracing::warn!(error = %e, "no block of texture memory");
        }
        if let Some(h) = &heap
            && let Err(e) = crate::host::resident(device, h).and_then(|()| crate::host::mapped(device))
        {
            tracing::warn!(error = %e, "a block of texture memory is not resident");
            return None;
        }
        if let Some(h) = &heap {
            crate::host::keep_low(device, h);
            crate::ledger::heap(h, "texture blocks");
        }
        heap
    })?;
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: the piece is no one else's; the heap lives while a piece of
    // it is taken.
    let result = unsafe { device.CreatePlacedResource(&heap, piece.start, &d, state, None, &mut made) };
    match (result, made) {
        (Ok(()), Some(made)) => {
            HELD.fetch_add(piece.len, Ordering::Relaxed);
            if give_back_with(&made, piece) {
                PLACED.lock().unwrap_or_else(|e| e.into_inner()).insert(made.as_raw() as usize, piece.block);
            }
            made_now(&made);
            #[cfg(feature = "diagnostics")]
            {
                crate::book::made(&made, || "a texture in a block".into());
                where_the_card_reads(&heap, &made, piece);
                crate::book::block(&heap, &made, piece.start, BLOCK);
                crate::book::note(made.as_raw() as usize, || {
                    let block = lock(&TEXTURES).blocks.get(piece.block).and_then(Option::as_ref).map(|b| (b.made, b.since));
                    let (submission, since) = block.unwrap_or_default();
                    format!(
                        "; piece {:#x}+{:#x} of block {} {:#x} made {:.1} s before it at submission {submission}, used before: {again}, made at submissions {:?}",
                        piece.start,
                        piece.len,
                        piece.block,
                        heap.as_raw() as usize,
                        now().saturating_sub(since) as f64 / 1e3,
                        crate::host::submissions()
                    )
                });
            }
            Some(made)
        }
        _ => {
            lock(&TEXTURES).give(piece, now());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_cut_aligned_and_join_again() {
        let mut r = Ranges::new(1024);
        assert_eq!(r.take(100, 64), Some(0));
        assert_eq!(r.take(100, 64), Some(128));
        assert_eq!(r.take(28, 4), Some(100));
        assert_eq!(r.take(2000, 4), None);
        r.give(128, 100);
        r.give(0, 100);
        assert!(!r.whole(1024));
        r.give(100, 28);
        assert!(r.whole(1024));
    }

    #[test]
    fn empty_blocks_stay_while_the_card_has_room() {
        assert_eq!(spares(Some([100, 84, 0, 0]), true), SPARE_KEPT);
        assert_eq!(spares(Some([100, 85, 0, 0]), true), SPARE);
        assert_eq!(spares(Some([100, 10, 0, 0]), false), SPARE);
        assert_eq!(spares(None, true), SPARE);
    }

    /// A pool of blocks `0..uses.len()`, each with one piece of `uses[i]`
    /// bytes taken (none for 0), and those pieces.
    fn pool_of(uses: &[u64]) -> (Pool<u32>, Vec<Piece>) {
        let mut pool = Pool::new(SPARE_KEPT);
        let mut pieces = Vec::new();
        for (i, &used) in uses.iter().enumerate() {
            let b = pool.add(i as u32, 0);
            if used > 0 {
                let block = pool.blocks[b].as_mut().unwrap();
                let start = block.free.take(used, 1).unwrap();
                block.taken = used;
                pieces.push(Piece { block: b, start, len: used });
            }
        }
        (pool, pieces)
    }

    fn draining(pool: &Pool<u32>) -> Vec<usize> {
        pool.blocks.iter().enumerate().filter_map(|(i, b)| b.as_ref()?.draining.map(|_| i)).collect()
    }

    #[test]
    fn blocks_are_emptied_while_the_use_is_over_the_line_and_much_is_free() {
        const MB: u64 = 1 << 20;
        // The 2026-12-05 run: 12,040 MB in use of 11,225, a line of 9,653, 2,416 MB free in blocks.
        let (budget, line) = (11_225 * MB, 9_653 * MB);
        let allowance = budget / 32;
        assert_eq!(drain_for(budget, 12_040 * MB, line, 2_416 * MB), Some(2_416 * MB - allowance));
        // Over the line with little free: on with those being emptied; less still: none.
        assert_eq!(drain_for(budget, 12_040 * MB, line, allowance), Some(0));
        assert_eq!(drain_for(budget, 12_040 * MB, line, allowance / 2), None);
        // Under the line: on with them just under it, none well under it.
        assert_eq!(drain_for(budget, line - BLOCK, line, 2_416 * MB), Some(0));
        assert_eq!(drain_for(budget, line - 3 * BLOCK, line, 2_416 * MB), None);
        assert_eq!(drain_for(0, 12_040 * MB, line, 2_416 * MB), None);
        // A small card: four blocks are allowed free.
        assert_eq!(drain_for(4 << 30, 4 << 30, 3 << 30, 5 * BLOCK), Some(BLOCK));
    }

    #[test]
    fn the_least_used_blocks_are_emptied_and_go_back_once_empty() {
        let (mut pool, pieces) = pool_of(&[BLOCK / 8, BLOCK / 2, BLOCK / 8 * 7, 0, BLOCK / 4, BLOCK / 4 * 3]);
        // Neither the empty block (a spare) nor one used over three quarters.
        pool.plan_drain(1000, BLOCK);
        assert_eq!(draining(&pool), [0, 4]);
        // Never more than half of the blocks.
        pool.plan_drain(1000, 10 * BLOCK);
        assert_eq!(draining(&pool), [0, 1, 4]);
        // No piece from them while another block has room or can be made...
        let (p, _, _) = pool.take(BLOCK / 16, 1, 1000, || None).unwrap();
        assert_eq!(p.block, 2);
        for _ in 0..2 {
            assert_eq!(pool.take(BLOCK / 2, 1, 1000, || None).unwrap().0.block, 3);
        }
        let (p, _, _) = pool.take(BLOCK / 2, 1, 1000, || Some(9)).unwrap();
        assert_eq!(pool.blocks[p.block].as_ref().unwrap().memory, 9);
        assert_eq!(pool.take(BLOCK / 2, 1, 1000, || None).unwrap().0.block, p.block);
        // ...and from one of them rather than none.
        let (p, _, _) = pool.take(BLOCK / 2, 1, 1000, || None).unwrap();
        assert!(draining(&pool).contains(&p.block));
        // Emptied, a block goes back whatever the spare count; the others stay.
        let blocks = pool.blocks();
        pool.give(pieces[3], 1000);
        assert_eq!(pieces[3].block, 4);
        pool.reclaim(1000 + REST, SPARE_KEPT, true);
        assert!(pool.blocks[4].is_none());
        assert_eq!((pool.blocks(), pool.given_back), (blocks - 1, 1));
    }

    #[test]
    fn over_the_line_a_block_being_emptied_takes_a_piece_before_one_is_made() {
        const GB: u64 = 1 << 30;
        let (budget, line) = (4 * GB, 3 * GB);
        let (mut pool, _) = pool_of(&[BLOCK / 8, BLOCK / 4, BLOCK / 8 * 7, BLOCK / 8 * 5]);
        pool.plan_drain(1000, 10 * BLOCK);
        assert_eq!(draining(&pool), [0, 1]);
        // Under the line: a new block, as before.
        pool.steer(1000, budget, line - 4 * BLOCK, line);
        assert!(draining(&pool).is_empty());
        pool.plan_drain(1000, 10 * BLOCK);
        let (p, _, _) = pool.take(BLOCK / 2, 1, 1000, || Some(9)).unwrap();
        assert_eq!(pool.blocks[p.block].as_ref().unwrap().memory, 9);
        // Over it: the fullest of those being emptied that has room, which is
        // then no longer emptied, and is left alone a while.
        let (mut pool, _) = pool_of(&[BLOCK / 8, BLOCK / 4, BLOCK / 8 * 7, BLOCK / 8 * 5]);
        pool.steer(1000, budget, line + GB, line);
        pool.plan_drain(1000, 10 * BLOCK);
        assert_eq!(draining(&pool), [0, 1]);
        let (p, _, _) = pool.take(BLOCK / 2, 1, 1000, || Some(9)).unwrap();
        assert_eq!((p.block, draining(&pool)), (1, vec![0]));
        assert_eq!(pool.blocks[1].as_ref().unwrap().left_until, 1000 + LEAVE_MS);
        // Then the other; with none of them left, a new block.
        assert_eq!(pool.take(BLOCK / 2, 1, 1000, || Some(9)).unwrap().0.block, 0);
        assert!(draining(&pool).is_empty());
        let (p, _, _) = pool.take(BLOCK / 2, 1, 1000, || Some(9)).unwrap();
        assert_eq!(pool.blocks[p.block].as_ref().unwrap().memory, 9);
    }

    #[test]
    fn blocks_that_do_not_empty_are_left_alone_a_while() {
        const GB: u64 = 1 << 30;
        let (budget, line) = (4 * GB, 3 * GB);
        let (mut pool, _) = pool_of(&[BLOCK / 8; 8]);
        // 7 blocks free of 8, 4 allowed: half of them (3.5 blocks free) are emptied.
        pool.steer(0, budget, line + GB / 2, line);
        assert_eq!(draining(&pool), [0, 1, 2, 3]);
        pool.steer(GIVE_UP_MS - 1, budget, line + GB / 2, line);
        assert_eq!(draining(&pool), [0, 1, 2, 3]);
        // A minute on, the others are chosen instead.
        pool.steer(GIVE_UP_MS, budget, line + GB / 2, line);
        assert_eq!((draining(&pool), pool.gave_up), (vec![4, 5, 6, 7], 4));
        // Well under the line, none.
        pool.steer(GIVE_UP_MS + 1000, budget, line - 3 * BLOCK, line);
        assert!(draining(&pool).is_empty());
    }

    #[test]
    fn textures_in_use_are_moved_from_the_emptiest_blocks_first_a_block_at_a_time() {
        const MB: u64 = 1 << 20;
        // (Taken in the block, the block, bytes, the texture.)
        let candidates = vec![
            (40 * MB, 7, 8 * MB, 70),
            (6 * MB, 3, 4 * MB, 30),
            (40 * MB, 7, 8 * MB, 71),
            (6 * MB, 3, 2 * MB, 31),
            (12 * MB, 5, 12 * MB, 50),
            (6 * MB, 9, 6 * MB, 90),
        ];
        // Block 3 whole, then block 9 (as empty), then block 5, which goes
        // past the budget; block 7 waits for the next sweep.
        assert_eq!(to_move(candidates.clone(), 16 * MB), [31, 30, 90, 50]);
        assert_eq!(to_move(candidates.clone(), 6 * MB), [31, 30]);
        assert_eq!(to_move(candidates.clone(), 1), [31]);
        assert_eq!(to_move(candidates.clone(), u64::MAX), [31, 30, 90, 50, 70, 71]);
        // Moving off (`VIbe_POOL_MOVE_MB=0`): none.
        assert!(to_move(candidates, 0).is_empty());
    }

    #[test]
    fn a_failed_block_is_not_retried_for_each_small_upload() {
        let mut pool: Pool<u32> = Pool::new(2);
        let calls = std::cell::Cell::new(0);
        let refuse = || { calls.set(calls.get() + 1); None };
        for size in [704008, 179720, 179720, 24080, 48648, 524288, 89616, 351760] {
            assert!(pool.take(size, 512, 12, refuse).is_none());
        }
        assert_eq!(calls.get(), 1);
        assert!(pool.take(24080, 512, 1012, || Some(1)).is_some());
    }

    #[test]
    fn budget_tick_reclaims_idle_blocks_without_reusing_live_or_resting_pieces() {
        let mut pool = Pool::new(STAGING_KEPT);
        let (held, _, _) = pool.take(BLOCK / 2, 1, 0, || Some(1)).unwrap();
        let (resting, _, _) = pool.take(BLOCK / 2, 1, 0, || Some(2)).unwrap();
        pool.give(resting, 0);
        for i in 0..12 {
            pool.add(i, 0);
        }
        pool.reclaim(0, SPARE_KEPT, true);
        assert_eq!(pool.blocks(), STAGING_KEPT + 1);
        pool.reclaim(REST - 1, SPARE, true);
        assert_eq!(pool.blocks(), SPARE + 1);
        assert_eq!(pool.resting.len(), 1);
        pool.reclaim(REST, 0, true);
        assert_eq!(pool.blocks(), 1);
        assert!(pool.resting.is_empty());
        pool.give(held, REST);
        pool.reclaim(2 * REST, 0, true);
        assert_eq!(pool.blocks(), 0);
    }

    #[test]
    fn pieces_never_overlap_and_rest_before_they_are_used_again() {
        let mut pool: Pool<u32> = Pool::new(SPARE);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        let mut taken: Vec<Piece> = Vec::new();
        for i in 0..500u64 {
            let (p, _, again) = pool.take(65536 * (1 + i % 7), 65536, 0, make).unwrap();
            assert!(!again);
            assert!(taken.iter().all(|q| q.block != p.block || p.start + p.len <= q.start || q.start + q.len <= p.start));
            taken.push(p);
        }
        let blocks = pool.blocks();
        assert!(blocks >= 2);
        // Given back at 10: not used again before 10 + REST.
        let first = taken[0];
        pool.give(first, 10);
        let (p, _, _) = pool.take(first.len, 65536, 10 + REST - 1, make).unwrap();
        assert_ne!((p.block, p.start), (first.block, first.start));
        let (q, _, again) = pool.take(first.len, 65536, 10 + REST, make).unwrap();
        assert_eq!((q.block, q.start, again), (first.block, first.start, true));
        // Everything back: the empty blocks past the spare ones go.
        for p in taken.drain(1..).chain([p, q]) {
            pool.give(p, 20);
        }
        pool.rested(20 + REST);
        assert_eq!(pool.blocks(), blocks.min(SPARE));
        // Too big for a block, and a block that cannot be made.
        assert!(pool.take(BLOCK, 65536, 30, make).is_none());
        let mut none: Pool<u32> = Pool::new(SPARE);
        assert!(none.take(65536, 65536, 0, || None).is_none());
    }

    #[test]
    fn pieces_come_from_blocks_older_than_the_lists_that_run() {
        let mut pool: Pool<u64> = Pool::new(SPARE_KEPT);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        let at = |started, finished| Ripe { started, finished, ahead: 2 };
        let take = |pool: &mut Pool<u64>, ripe| pool.take_ripe(BLOCK / 2, 65536, 0, ripe, false, make).unwrap().1;
        // Nothing runs: at once, and two are made ahead, one a time.
        assert_eq!(take(&mut pool, at(0, 0)), 1);
        assert_eq!(made.get(), 2);
        assert_eq!(take(&mut pool, at(0, 0)), 1);
        assert_eq!(made.get(), 3);
        // 4 is made while submission 5 runs.
        assert_eq!(take(&mut pool, at(5, 4)), 2);
        assert_eq!(made.get(), 4);
        assert_eq!(take(&mut pool, at(5, 4)), 2);
        assert_eq!(take(&mut pool, at(6, 4)), 3);
        assert_eq!(take(&mut pool, at(6, 4)), 3);
        // None is ripe: the oldest; it is ripe once 5 has finished.
        assert_eq!(take(&mut pool, at(7, 4)), 4);
        assert_eq!(take(&mut pool, at(7, 5)), 4);
        // A whole block's worth too.
        assert_eq!(pool.take_ripe(BLOCK, 65536, 0, at(8, 7), false, make).unwrap().1, 5);
        // Off: the first with room, whatever its age, none ahead.
        let n = made.get();
        assert_eq!(pool.take(BLOCK / 2, 65536, 0, make).unwrap().1, 6);
        assert_eq!(made.get(), n);
        assert!(pool.take(BLOCK, 65536, 0, make).is_none());
    }

    /// A pooled texture's piece comes back when its last reference goes, not
    /// before; its staging piece begins as zeros.
    #[test]
    fn cold_textures_go_to_blocks_of_their_own() {
        let mut pool: Pool<u32> = Pool::new(SPARE_KEPT);
        let mut n = 0;
        let mut make = || {
            n += 1;
            Some(n)
        };
        let warm = pool.take_ripe(BLOCK / 8, 1, 0, Ripe::ALL, false, &mut make).unwrap();
        let cold = pool.take_ripe(BLOCK / 8, 1, 0, Ripe::ALL, true, &mut make).unwrap();
        assert_ne!(warm.0.block, cold.0.block, "a cold texture is not cut from a warm block with room");
        assert_eq!(pool.take_ripe(BLOCK / 8, 1, 0, Ripe::ALL, false, || None).unwrap().0.block, warm.0.block);
        assert_eq!(pool.take_ripe(BLOCK / 8, 1, 0, Ripe::ALL, true, || None).unwrap().0.block, cold.0.block);
    }

    #[test]
    fn the_plain_take_never_cuts_from_a_cold_block() {
        let mut pool: Pool<u32> = Pool::new(SPARE_KEPT);
        pool.add_class(1, 0, true);
        let p = pool.take(BLOCK / 4, 1, 0, || Some(2)).unwrap();
        assert_eq!(p.1, 2, "a new warm block, not the empty cold one");
    }

    #[test]
    fn a_texture_gives_its_piece_back_when_it_goes() {
        let Some(host) = crate::host::host() else { return };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 256,
            Height: 256,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        // SAFETY: a valid description.
        let Some(t) = (unsafe { texture(&host.device, &desc, D3D12_RESOURCE_STATE_COMMON) }) else { return };
        assert_eq!(crate::host::references(&t), 1, "what the texture holds is no reference to it");
        let resting = || lock(&TEXTURES).resting.len();
        let before = resting();
        let other = t.clone();
        drop(t);
        assert_eq!(resting(), before);
        drop(other);
        assert_eq!(resting(), before + 1);
        // SAFETY: the piece's mapping, 4096 bytes of it ours.
        unsafe {
            let (piece, _, at, data) = staging(host, 4096).unwrap();
            assert!(at.is_multiple_of(512));
            std::ptr::write_bytes(data, 0xAB, 4096);
            drop(piece);
            lock(&STAGING).rested(u64::MAX);
            let (_piece, _, _, data) = staging(host, 4096).unwrap();
            assert!((0..4096).all(|i| *data.add(i) == 0));
            // SAFETY: plain query.
            assert!(host.device.GetDeviceRemovedReason().is_ok());
        }
    }
}
