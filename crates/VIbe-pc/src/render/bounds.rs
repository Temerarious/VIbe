//! How far the particles of each effect reach, while the card works that out.
//!
//! One program moves the particles and widens a box for each effect, by the smallest and the largest of all: six numbers that every particle
//! changes, in a buffer the processor reads some frames later. So the buffer is the title's own memory, and on a PC each of those changes goes
//! over the bus and back. Here the program works in memory of the card's: the boxes are copied there before the first dispatch of a run of them, and
//! back behind the last, before anything else is recorded. Everybody but the program finds them where they always were.
//!
//! `VIbe_FIX_BOUNDS=0`: it works in the title's memory.
use super::super::plan::TableView;
use super::*;

/// The program, and the bytes of its buffer: 512 boxes of 28.
const PROGRAM: u64 = 0x6608_1415_3af4_3185;
const BYTES: u64 = 512 * 28;

/// The boxes lie with the card: whose they are, which entry of which table shows them, and the view the program has in its place.
pub(super) struct Bounds {
    address: u64,
    pub(super) entry: (u8, u32),
    pub(super) slot: u32,
    buffer: ID3D12Resource,
}

pub(super) fn has(p: &Program) -> bool {
    p.computes(PROGRAM)
}

impl Recorder {
    /// Before the arguments of a dispatch of the program: its boxes come to the card, if they are not there yet.
    ///
    /// # Safety
    /// See [`Self::begin`].
    pub(super) unsafe fn bounds_here(&mut self, pipe: Pipe, made: &Made) {
        // (The other queue may run beside this one, and there is one buffer.)
        let found = if fixes::bounds() && pipe == Pipe::Compute {
            // SAFETY: the caller's.
            unsafe { self.find_bounds(pipe, made) }
        } else {
            None
        };
        if let (Some(b), Some((address, entry))) = (&self.bounds, found)
            && (b.address, b.entry) == (address, entry)
        {
            return;
        }
        self.bounds_home();
        let Some((address, entry)) = found else { return };
        let r = self.shared();
        let made = r.bounds.get_or_init(|| super::super::sheet::buffer(&r.device, BYTES.next_multiple_of(65536), D3D12_HEAP_TYPE_DEFAULT).ok());
        let Some(buffer) = made.clone() else {
            r.why("no memory of the card's for the particles' bounds");
            return;
        };
        let slot = self.ring_slots(1);
        r.views.of_bytes(slot, &buffer, BYTES);
        self.copy_bounds(address, &buffer, true);
        self.tally.bounds += 1;
        self.bounds = Some(Bounds { address, entry, slot, buffer });
    }

    /// Something else is about to be recorded, or the list ends: the boxes go back.
    pub(super) fn bounds_home(&mut self) {
        if let Some(b) = self.bounds.take() {
            self.copy_bounds(b.address, &b.buffer, false);
        }
    }

    fn copy_bounds(&mut self, address: u64, ours: &ID3D12Resource, here: bool) {
        let r = self.shared();
        let Some((theirs, at)) = r.space.place(address) else { return };
        let list = self.list();
        // (What was written before is there for the copy, and what comes finds what it wrote.)
        self.tracker.memory();
        self.tracker.emit(&list);
        // SAFETY: a list that is open; runs inside live buffers ([`Self::find_bounds`]).
        unsafe { if here { list.CopyBufferRegion(ours, 0, theirs, at, BYTES) } else { list.CopyBufferRegion(theirs, at, ours, 0, BYTES) } };
        self.worked = true;
        self.tracker.memory();
    }

    /// The boxes' address and their entry among the views the program writes, if they lie in the title's own memory and nothing else it has shows them.
    unsafe fn find_bounds(&mut self, pipe: Pipe, made: &Made) -> Option<(u64, (u8, u32))> {
        let stage = made.plan.stages.first()?;
        // SAFETY: the caller's: the engine's own tables, and records it wrote.
        unsafe {
            let roots = pipe.roots(self.ctx)?;
            (0..4).for_each(|i| self.table(pipe, 1, i, &roots));
            let mut shown = |slot: u8, entry: u32| {
                let record = self.cell(1, roots.table_at(slot)?, entry).record;
                if record == 0 { None } else { self.r.views.bytes_shown(record) }
            };
            let of = |v: &TableView| (v.slot, v.entry);
            let written: Vec<_> = stage.uavs.iter().flat_map(|run| &run.views).map(|(_, v)| of(v)).collect();
            let (address, entry) = written.iter().find_map(|&(slot, entry)| shown(slot, entry).filter(|b| b.1 == BYTES).map(|b| (b.0, (slot, entry))))?;
            let read = stage.srvs.iter().flat_map(|run| &run.views).map(|(_, v)| of(v));
            let read = read.chain(stage.raw_srvs.iter().map(|v| (v.slot, v.entry)));
            let others = written.iter().copied().filter(|&e| e != entry).chain(read);
            let alone = others.into_iter().all(|(slot, e)| shown(slot, e).is_none_or(|(at, len)| at + len <= address || address + BYTES <= at));
            (alone && self.r.space.in_titles(address, BYTES)).then_some((address, entry))
        }
    }
}
