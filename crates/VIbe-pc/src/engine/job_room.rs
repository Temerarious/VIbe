//! More room for the engine's jobs.
//!
//! A job is written down in a pool of 448 places before it goes into a queue, and has its place until it is done. Who finds none free looks again, 10,000
//! times in about a second, and then the engine stops itself, at +0x54a19. While something large is loaded the workers make models, and each starts jobs of
//! its own on the way. Ten of them stood there at the same moment, 448 of 448 in use: those who should have done the jobs were waiting for a place.
//!
//! The pool has four times the places now. A queue holds 2,048 jobs, so all of them still go into one. Most jobs somebody waits for take a place in a second
//! pool as well, and there the engine stops itself at once if none is free (+0x54d4e): that one has four times as many, too. Both numbers are in the
//! engine's list of pools, so what it says is asked first. The log says how many are in use. `VIbe_PC_JOB_ROOM=0` leaves both as the engine has them.
//!
//! Adapted from Darner by TrustNo1 (`engine/job_room.rs`, 284e2daf, GPL-3.0-or-later), with a switch, and both places compared before either changes.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

use crate::engine::title_code::{self, Site};

/// Where the engine asks its list of pools how many places the jobs have, and how many what is waited for.
const JOBS_ASKS: Site = Site { at: 0x05B7_B100, bytes: &[0xE8, 0x3B, 0x3E, 0x55, 0xFF] };
const WAITED_ASKS: Site = Site { at: 0x05B7_B080, bytes: &[0xE8, 0xBB, 0x3E, 0x55, 0xFF] };
/// The look into that list: the list, its length, the pool's name as a number, what is said if it is not there.
const LIST: usize = 0x050C_EF40;
type Places = unsafe extern "system" fn(usize, u32, u32, u32) -> u32;

/// As many times the places.
const TIMES: u32 = 4;
/// Never more jobs than a queue holds, with some to spare.
const QUEUE: u32 = 2000;
/// A handle has 17 bits for the place; the last two numbers mean something else.
const HANDLE: u32 = 0x1_FFFE;

/// Where the engine has the pools' addresses, and in a pool: how many places there are, and how many are in use.
const JOBS: usize = 0x0764_A8F0;
const WAITED: usize = 0x098F_14E8;
const COUNT: usize = 0xC;
const USED: usize = 0x10;

/// Nought until both places are changed.
static BASE: AtomicUsize = AtomicUsize::new(0);
static ENGINES: AtomicUsize = AtomicUsize::new(0);
/// The most of each seen in use at the start of a frame.
static MOST: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// How many places a pool gets that would have `own`. Never fewer.
fn room(own: u32, most: u32) -> u32 {
    own.saturating_mul(TIMES).min(most).max(own)
}

unsafe extern "system" fn jobs(list: usize, length: u32, name: u32, without: u32) -> u32 {
    // SAFETY: the engine's own function, with what it was called with.
    room(unsafe { ask(list, length, name, without) }, QUEUE)
}

unsafe extern "system" fn waited(list: usize, length: u32, name: u32, without: u32) -> u32 {
    // SAFETY: as above.
    room(unsafe { ask(list, length, name, without) }, HANDLE - 1)
}

unsafe fn ask(list: usize, length: u32, name: u32, without: u32) -> u32 {
    // SAFETY: `place` stored the function before the engine could call; it has this signature.
    unsafe { std::mem::transmute::<usize, Places>(ENGINES.load(Acquire))(list, length, name, without) }
}

/// How many places are in use in the pool whose address is at `pool`, and how many there are; none before the engine has made it.
///
/// # Safety
/// `base` is where the program of this build is mapped.
unsafe fn used(base: usize, pool: usize) -> Option<(u32, u32)> {
    // SAFETY: by contract; the engine sets the address once the pool is made, and keeps the pool to its end.
    unsafe {
        let pool = (*((base + pool) as *const AtomicUsize)).load(Relaxed);
        let at = |field: usize| (*((pool + field) as *const AtomicU32)).load(Relaxed);
        (pool != 0).then(|| (at(USED), at(COUNT)))
    }
}

/// Once a frame.
pub(super) fn look() {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return;
    }
    for (pool, most) in [JOBS, WAITED].into_iter().zip(&MOST) {
        // SAFETY: the base `install` was given.
        if let Some((used, _)) = unsafe { used(base, pool) } {
            most.fetch_max(used, Relaxed);
        }
    }
}

/// How full they are, for the log.
pub(crate) fn line() -> Option<String> {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return None;
    }
    // SAFETY: the base `install` was given.
    let [jobs, waited] = [JOBS, WAITED].map(|pool| unsafe { used(base, pool) });
    let ((now, of), (held, room)) = (jobs?, waited?);
    let [most, held_most] = [&MOST[0], &MOST[1]].map(|m| m.load(Relaxed));
    Some(format!(
        "the engine's jobs written down: {now} of {of}, at most {} when a frame began; waited for: {held} of {room}, at most {}",
        most.max(now),
        held_most.max(held)
    ))
}

/// # Safety
/// The program of this build, or a test's image with both places, is mapped at `base`, and nothing of it runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    let all = [(&WAITED_ASKS, waited as *const () as usize), (&JOBS_ASKS, jobs as *const () as usize)];
    // SAFETY: by contract.
    unsafe { title_code::compare(base, &all.map(|(site, _)| site))? };
    ENGINES.store(base + LIST, Release);
    // (What is waited for first: more jobs with no more of those would only end the game elsewhere.)
    for (site, ours) in all {
        let old = site.bytes.try_into().expect("a call has five bytes");
        // SAFETY: by contract; ours take and give what the engine's does.
        unsafe { VIbe_loader::call_site(base + site.at, old, ours) }.map_err(|e| format!("+{:#x}: {e}", site.at))?;
    }
    BASE.store(base, Release);
    Ok(())
}

pub(super) fn install(base: usize) {
    title_code::guard(
        "VIbe_PC_JOB_ROOM",
        "room for more jobs",
        "loading much at once can end the game",
        // SAFETY: the mapped image of the build, before any title thread runs.
        || unsafe { place(base) },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_gets_more_places_and_never_fewer() {
        assert_eq!(room(448, QUEUE), 1792);
        // More jobs than a queue holds would write over those that wait in it.
        assert_eq!(room(900, QUEUE), 2000);
        const { assert!(QUEUE < 2048) };
        // What the engine wants stays, also where that is more.
        assert_eq!(room(3000, QUEUE), 3000);
        assert_eq!(room(0, QUEUE), 0);
        assert_eq!(room(1024, HANDLE - 1), 4096);
        assert_eq!(room(100_000, HANDLE - 1), 0x1_FFFD);
        assert_eq!(room(u32::MAX, HANDLE - 1), u32::MAX);
    }

    #[test]
    fn both_places_ask_the_engines_list() {
        for site in [JOBS_ASKS, WAITED_ASKS] {
            assert_eq!(site.bytes[0], 0xE8);
            let by = i32::from_le_bytes(site.bytes[1..].try_into().unwrap());
            assert_eq!((site.at + 5).wrapping_add_signed(by as isize), LIST);
        }
    }

    #[test]
    fn other_code_at_either_place_leaves_both_alone() {
        let sites = [&JOBS_ASKS, &WAITED_ASKS];
        title_code::image::Image::new(&sites).refuses_other_code(&sites, place);
    }

    #[test]
    fn a_pool_says_how_full_it_is_once_it_is_there() {
        let pool = [0u32, 0, 0, 1792, 448];
        let mut base = 0usize;
        let at = &raw mut base;
        // SAFETY: the test's own words, in the place of the engine's.
        unsafe {
            assert_eq!(used(at as usize, 0), None);
            at.write(pool.as_ptr() as usize);
            assert_eq!(used(at as usize, 0), Some((448, 1792)));
        }
    }
}
