//! Which tile of which heap a granule of the space gets ([`super::space`]). Bookkeeping alone.
//!
//! The card has its memory back a heap at a time, so one granule in use keeps all of its heap. What is taken next therefore comes from where little is
//! left: heaps that are nearly full fill up, and the others get the chance to run empty. But not a piece here and a piece there: tiles of one heap are
//! shown in a window with one call, those of ten heaps with ten. So whoever needs many at once gets the fullest heap that still has room for all of them
//! (or for [`TOGETHER`]), and only what is left over goes into the small gaps.
//! Taken from another port under the GPL-3.0-or-later. Without it ([`Free::in_order`]) the first free tile of the first heap is taken.

use std::collections::BTreeSet;

/// Tiles a heap can have here.
pub(super) const MOST: u32 = 64;
/// So many granules lie in one heap where it can be had. Beyond that a call more does not matter.
const TOGETHER: u32 = 16;

/// The tiles nobody has.
pub(super) struct Free {
    /// Of each heap: a bit for a tile.
    of: Vec<u64>,
    /// The heaps with so many of them.
    with: Vec<BTreeSet<u32>>,
    all: usize,
    /// The first one that is free is taken, wherever it lies.
    in_order: bool,
}

impl Default for Free {
    fn default() -> Self {
        Free { of: Vec::new(), with: vec![BTreeSet::new(); MOST as usize + 1], all: 0, in_order: false }
    }
}

impl Free {
    pub(super) fn in_order() -> Free {
        Free { in_order: true, ..Free::default() }
    }

    pub(super) fn len(&self) -> usize {
        self.all
    }

    /// Sets which tiles of a heap are free.
    fn set(&mut self, heap: u32, tiles: u64) {
        let n = heap as usize;
        if self.of.len() <= n {
            self.of.resize(n + 1, 0);
        }
        let before = std::mem::replace(&mut self.of[n], tiles);
        self.with[before.count_ones() as usize].remove(&heap);
        if tiles != 0 {
            self.with[tiles.count_ones() as usize].insert(heap);
        }
        self.all = self.all + tiles.count_ones() as usize - before.count_ones() as usize;
    }

    /// A heap of so many tiles is there, and nobody has any of them.
    pub(super) fn heap(&mut self, heap: u32, tiles: u32) {
        self.set(heap, u64::MAX >> (MOST - tiles));
    }

    /// A heap is not to be had any more.
    pub(super) fn gone(&mut self, heap: u32) {
        self.set(heap, 0);
    }

    /// A tile is free again.
    pub(super) fn gives(&mut self, (heap, tile): (u32, u32)) {
        let tiles = self.of[heap as usize] | 1 << tile;
        self.set(heap, tiles);
    }

    /// A tile for whoever needs so many, this one included. `last`: the heap they had the one before from, for they get that one's as long as it has any.
    pub(super) fn takes(&mut self, wanted: u32, last: &mut Option<u32>) -> Option<(u32, u32)> {
        let of = |heap: u32| self.of.get(heap as usize).copied().unwrap_or(0);
        let heap = if self.in_order { self.with[1..].iter().filter_map(|heaps| heaps.first().copied()).min() } else { last.filter(|&h| of(h) != 0).or_else(|| self.heap_for(wanted)) }?;
        let tiles = of(heap);
        let tile = tiles.trailing_zeros();
        self.set(heap, tiles & !(1 << tile));
        *last = Some(heap);
        Some((heap, tile))
    }

    /// The fullest one with room for so many, or else the one with the most room.
    fn heap_for(&self, wanted: u32) -> Option<u32> {
        let enough = wanted.clamp(1, TOGETHER) as usize;
        let mut all = self.with[enough..].iter().chain(self.with[1..enough].iter().rev());
        all.find_map(|heaps| heaps.first().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes so many at once: which heaps they are from, and how many of each.
    fn take(free: &mut Free, many: u32) -> Vec<(u32, u32)> {
        let mut last = None;
        let mut got: Vec<(u32, u32)> = Vec::new();
        for left in (1..=many).rev() {
            let (heap, _) = free.takes(left, &mut last).expect("a tile");
            match got.last_mut() {
                Some((h, n)) if *h == heap => *n += 1,
                _ => got.push((heap, 1)),
            }
        }
        got
    }

    #[test]
    fn many_come_from_one_heap_and_few_fill_the_gaps() {
        let mut free = Free::default();
        assert_eq!((free.len(), free.takes(1, &mut None)), (0, None));
        (0..3).for_each(|h| free.heap(h, 64));
        assert_eq!(free.len(), 192);
        // The first heap keeps a gap of four, the second one of twenty.
        assert_eq!(take(&mut free, 60), [(0, 60)]);
        assert_eq!(take(&mut free, 44), [(1, 44)]);
        // One goes into the smallest gap. Eight do not fit there, but in the next, and so do as many as count as many.
        assert_eq!(take(&mut free, 1), [(0, 1)]);
        assert_eq!(take(&mut free, 8), [(1, 8)]);
        assert_eq!(take(&mut free, 14), [(2, 14)]);
        // More than any heap has: first as much as can be had in one, then the rest where it fits.
        assert_eq!(take(&mut free, 64), [(2, 50), (1, 12), (0, 2)]);
        assert_eq!((free.len(), free.takes(1, &mut None)), (1, Some((0, 63))));
        assert_eq!(free.takes(5, &mut Some(0)), None);
    }

    #[test]
    fn in_order_the_first_free_one_is_taken() {
        let mut free = Free::in_order();
        (0..2).for_each(|h| free.heap(h, 64));
        assert_eq!(take(&mut free, 70), [(0, 64), (1, 6)]);
        free.gives((0, 9));
        assert_eq!(take(&mut free, 3), [(0, 1), (1, 2)]);
    }

    #[test]
    fn tiles_come_back_and_heaps_go() {
        let mut free = Free::default();
        free.heap(0, 16);
        free.heap(1, 16);
        assert_eq!(take(&mut free, 20), [(0, 16), (1, 4)]);
        free.gives((0, 7));
        free.gives((0, 3));
        // The lowest first; and the first heap has the smaller gap.
        assert_eq!((free.takes(1, &mut None), free.takes(1, &mut None), free.len()), (Some((0, 3)), Some((0, 7)), 12));
        free.gone(1);
        assert_eq!((free.len(), free.takes(1, &mut None)), (0, None));
        free.heap(1, 16);
        assert_eq!((free.len(), take(&mut free, 16)), (16, vec![(1, 16)]));
    }

    #[test]
    fn what_is_taken_is_never_given_twice() {
        let mut free = Free::default();
        let (mut had, mut heaps, mut seed) = (BTreeSet::new(), 0, 1u64);
        for _ in 0..20_000 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let n = (seed >> 33) as u32;
            if n % 5 < 3 {
                let (mut last, many) = (None, 1 + n / 8 % 24);
                for left in (1..=many).rev() {
                    let tile = free.takes(left, &mut last).unwrap_or_else(|| {
                        free.heap(heaps, 16);
                        heaps += 1;
                        free.takes(left, &mut last).expect("a new heap has some")
                    });
                    assert!(tile.1 < 16 && had.insert(tile), "{tile:?} twice");
                }
            } else {
                for _ in 0..n / 8 % 40 {
                    let Some(&tile) = had.range((n % heaps.max(1), 0)..).next() else { break };
                    had.remove(&tile);
                    free.gives(tile);
                }
            }
            assert_eq!(free.len() + had.len(), heaps as usize * 16);
        }
    }
}
