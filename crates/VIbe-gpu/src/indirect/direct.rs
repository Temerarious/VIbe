//! Indirect executions run where the title's record is, in its host copy,
//! with no clamp pass (`VIbe_INDIRECT_DIRECT`, off by default).
//!
//! With the switch an indirect draw, mesh dispatch or dispatch is recorded
//! as one `ExecuteIndirect` that reads the title's argument (and count)
//! buffer's host copy: no compute pass of ours, no scratch buffer, no two
//! full waits around it, and no binding of our pipeline that the title's has
//! to be bound again after. By the title's ordering a record holds what its
//! writer put there when it is executed (the title's barrier before the
//! execution, which becomes a wait for every shader write in
//! `crate::list`). A VTLE build runs its records so and found that a clamp
//! pass per record changed the counts of none.
//!
//! What makes it safe is that the writers ran. A record no writer filled
//! keeps what the title left in the slot (all ones), and a draw of four
//! billion vertices or a dispatch past the host's limits runs until the
//! display driver is reset: a VTLE build that ran its records directly with
//! nothing more hung the card in 8 of 10 runs. So every draw or dispatch
//! that may have written a record and did not run is noted
//! ([`writer_dropped`]), and from that frame to [`HOLD`] frames after it no
//! record is run directly ([`now`] gives 0): they go through the clamp as
//! without the switch. What counts as such a writer: a draw or dispatch
//! whose pipeline is not made or was refused (what it writes is not known),
//! and one whose shaders store to buffers that could not be bound. Not: a
//! stage of the structure builder while it is off (its own indirect
//! executions are dropped with it), and a draw whose shaders store to no
//! buffer.
//!
//! Kept clamped in any case: the dispatches of the programs in [`OVER`],
//! whose writer's arithmetic lets a record ask for more than 65,535 groups
//! in x at a render size the title is given (the clamp cuts those to what
//! the card runs), and records or counts not 4 bytes aligned (the host
//! refuses those).
//!
//! Modes:
//! - `1`: every record direct but those above.
//! - `2`: as 1, but draws and indexed draws are still clamped: the
//!   diagnostics run of 04:23 on 9 December lost the device in a direct
//!   indirect draw (vertex 25ebc92075b62822, then 1d7b30217b395cd8; kind 0,
//!   the list's executions 13 to 16, at the world's first frames), a record
//!   the clamp would have run empty. Draws are some 340 of 4,800 executions
//!   a frame; mesh dispatches (3,500) and dispatches (950) stay direct.
//! - `3`: as 1, but mesh dispatches are still clamped (the clamp runs a mesh
//!   record as `x, 1, 1`; direct, the card reads the record's y and z words as
//!   the title left them).
//!
//! shortcut: what was dropped is not matched to the records it writes: any
//! such drop holds every record back. A writer dropped in every frame keeps
//! the direct path off for the whole run; the line in the log says so
//! ("frames held back").
//! shortcut: a list recorded on another thread before the drop was noted, in
//! the same frame, has its records direct already.
//! shortcut: nothing bounds a direct record otherwise. The list's budget does
//! not apply to direct records.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How indirect executions run: 0 clamped (the switch off), 1 direct, 2
/// direct but draws clamped, 3 direct but mesh dispatches clamped.
pub(crate) fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = parse(std::env::var("VIbe_INDIRECT_DIRECT").ok().as_deref());
        if mode != 0 {
            tracing::info!(
                mode,
                hold_frames = HOLD,
                "indirect executions read their records where the title wrote them, with no clamp pass; a frame \
                 with a dropped writer and the {HOLD} after it go through the clamp; {} programs' dispatches stay \
                 clamped (VIbe_INDIRECT_DIRECT)",
                OVER.len()
            );
        }
        mode
    })
}

/// [`mode`] from the switch's value.
fn parse(value: Option<&str>) -> u8 {
    match value.map(str::trim) {
        Some("1") => 1,
        Some("2") => 2,
        Some("3") => 3,
        _ => 0,
    }
}

/// The programs whose indirect dispatches stay clamped: by their writer's
/// arithmetic the record can ask for more than 65,535 groups in x at a
/// render size the title is given. By hash (the first 16 hex digits of the
/// container's BLAKE3, as `crate::pipeline` names shaders), in order. The
/// list a VTLE build found by a census of every dispatch.
pub(crate) const OVER: &[&str] = &[
    "0ea6fac38d096770",
    "1f1fbd86759b3da2",
    "2dc364df5d3278b8",
    "34992f2b65a789a5",
    "559d9f0184e15fe3",
    "71883e40620a567a",
    "940c2635dc1312f4",
    "b96880482a17f632",
    "c4183d3cbee28e8e",
    "cad2edef5ecea3ba",
    "e4a9f58e3acfcf7b",
];

/// PC numbering of indirect argument kinds.
const DISPATCH: u32 = 2;
const MESH: u32 = 10;

/// Whether an execution of `kind` (PC numbering) by the program `hash` (a
/// dispatch's compute program) reads its record where it is, in `mode`,
/// with the record at `offset` and the count at `count_offset` of their
/// copies.
pub(crate) fn runs_direct(mode: u8, kind: u32, hash: Option<&str>, offset: u64, count_offset: Option<u64>) -> bool {
    if mode == 0 || !offset.is_multiple_of(4) || count_offset.is_some_and(|at| !at.is_multiple_of(4)) {
        return false;
    }
    match kind {
        DISPATCH => hash.is_some_and(|h| OVER.binary_search(&h).is_err()),
        MESH => mode != 3,
        _ => mode != 2,
    }
}

/// The frames after a dropped writer's in which records still go through the
/// clamp: a record written in one frame and executed in the next is the
/// longest the title keeps one.
const HOLD: u64 = 2;

/// The frame a writer was last dropped in (`u64::MAX`: none yet).
static LAST_DROP: AtomicU64 = AtomicU64::new(u64::MAX);
/// Since the last line: writers dropped, executions run directly, executions
/// clamped because a writer was dropped, executions clamped for another
/// reason (a program of [`OVER`], a mesh dispatch in mode 3, alignment).
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// A draw or dispatch that may write indirect records did not run on the
/// host. `what` names it for the log (the first 8 and then every power of
/// two). Nothing without the switch.
pub(crate) fn writer_dropped(what: impl FnOnce() -> String) {
    if mode() == 0 {
        return;
    }
    LAST_DROP.store(crate::frame::current(), Relaxed);
    COUNTS[0].fetch_add(1, Relaxed);
    static ALL: AtomicU64 = AtomicU64::new(0);
    let n = ALL.fetch_add(1, Relaxed) + 1;
    if n <= 8 || n.is_power_of_two() {
        tracing::info!(
            n,
            frame = crate::frame::current(),
            what = %what(),
            "a writer did not run: indirect records go through the clamp for this frame and the next {HOLD} \
             (VIbe_INDIRECT_DIRECT)"
        );
    }
}

/// Whether records are held back in frame `now` for a writer last dropped in
/// frame `last`.
fn held(last: u64, now: u64) -> bool {
    last != u64::MAX && now <= last.saturating_add(HOLD)
}

/// The mode for an execution recorded now: [`mode`], or 0 (clamped) while a
/// dropped writer holds the records back.
pub(crate) fn now() -> u8 {
    let mode = mode();
    if mode == 0 {
        return 0;
    }
    if held(LAST_DROP.load(Relaxed), crate::frame::current()) {
        return 0;
    }
    mode
}

/// One execution recorded: `direct`, or clamped, and then `held` if only
/// because a writer was dropped.
pub(crate) fn counted(direct: bool, held: bool) {
    if mode() == 0 {
        return;
    }
    COUNTS[if direct { 1 } else if held { 2 } else { 3 }].fetch_add(1, Relaxed);
}

/// The line for the last `frames` frames, and counting starts anew. `None`
/// without the switch.
pub(crate) fn line(frames: f64) -> Option<String> {
    if mode() == 0 {
        return None;
    }
    let [dropped, direct, held, clamped] = std::array::from_fn(|i| COUNTS[i].swap(0, Relaxed));
    Some(text([dropped, direct, held, clamped], frames))
}

fn text([dropped, direct, held, clamped]: [u64; 4], frames: f64) -> String {
    let f = frames.max(1.0);
    format!(
        "indirect executions per frame (VIbe_INDIRECT_DIRECT): {:.0} read where the title wrote them, {:.0} clamped \
         because a writer did not run, {:.0} clamped as always (programs that may ask for more groups than the card \
         runs, unaligned records{}); writers that did not run: {:.2} a frame",
        direct as f64 / f,
        held as f64 / f,
        clamped as f64 / f,
        match mode() {
            2 => ", draws",
            3 => ", mesh dispatches",
            _ => "",
        },
        dropped as f64 / f,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_takes_one_two_or_three_only() {
        assert_eq!(parse(Some("1")), 1);
        assert_eq!(parse(Some(" 1 ")), 1);
        assert_eq!(parse(Some("2")), 2);
        assert_eq!(parse(Some("3")), 3);
        assert_eq!(parse(None), 0);
        assert_eq!(parse(Some("0")), 0);
        assert_eq!(parse(Some("4")), 0);
        assert_eq!(parse(Some("yes")), 0);
    }

    #[test]
    fn the_programs_kept_clamped_are_in_order() {
        assert!(OVER.windows(2).all(|w| w[0] < w[1]));
        assert!(OVER.iter().all(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())));
    }

    #[test]
    fn a_dropped_writer_holds_its_frame_and_the_next_two() {
        assert!(!held(u64::MAX, 0));
        assert!(!held(u64::MAX, u64::MAX));
        assert!(held(10, 10));
        assert!(held(10, 10 + HOLD));
        assert!(!held(10, 11 + HOLD));
        // A drop noted by a thread already in the next frame.
        assert!(held(10, 9));
        assert!(held(u64::MAX - 1, u64::MAX - 1));
    }

    #[test]
    fn what_runs_direct() {
        // Mode 0 clamps everything.
        for kind in [0, 1, DISPATCH, MESH] {
            assert!(!runs_direct(0, kind, Some("0123456789abcdef"), 0, None));
        }
        // Draws and indexed draws, with or without a count.
        assert!(runs_direct(1, 0, None, 16, None));
        assert!(runs_direct(1, 1, None, 20, Some(4)));
        // Unaligned records or counts stay clamped.
        assert!(!runs_direct(1, 0, None, 18, None));
        assert!(!runs_direct(1, 0, None, 16, Some(6)));
        // Dispatches: direct unless the program is one of [`OVER`], or unknown.
        assert!(runs_direct(1, DISPATCH, Some("0123456789abcdef"), 0, None));
        assert!(!runs_direct(1, DISPATCH, Some("1f1fbd86759b3da2"), 0, None));
        assert!(!runs_direct(1, DISPATCH, None, 0, None));
        // Mesh dispatches: direct in mode 1, clamped in mode 3.
        assert!(runs_direct(1, MESH, None, 0, None));
        assert!(!runs_direct(3, MESH, None, 0, None));
        assert!(runs_direct(3, 0, None, 0, None));
        // Mode 2: draws and indexed draws clamped, the rest direct.
        assert!(!runs_direct(2, 0, None, 16, None));
        assert!(!runs_direct(2, 1, None, 20, None));
        assert!(runs_direct(2, MESH, None, 0, None));
        assert!(runs_direct(2, DISPATCH, Some("0123456789abcdef"), 0, None));
    }

    #[test]
    fn the_line_gives_each_count_per_frame() {
        let line = text([3, 3_000, 600, 30], 3.0);
        assert!(line.contains(": 1000 read where the title wrote them, 200 clamped because"), "{line}");
        assert!(line.contains(", 10 clamped as always"), "{line}");
        assert!(line.contains("did not run: 1.00 a frame"), "{line}");
    }
}
