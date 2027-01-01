//! What is changed in the engine itself, apart from the functions that reached for the console (those are [`crate::render`]'s, [`crate::system`]'s
//! and the sound's): mistakes of its own that a PC brings out, sizes it has for one screen only, and what the player's settings ask of it.
//!
//! All of it is of one build of the game. Every change compares the bytes it replaces first; one that does not fit stops the start, for then the
//! program is not the one these tables are of.
use std::sync::atomic::AtomicUsize;

use VIbe_game::hooks::{Function, Hooks};

mod addon_records;
mod at_speed;
mod audio_cmd_ring;
mod batches;
pub mod budget;
pub mod crowds;
pub mod effects;
mod event_pool;
pub mod first_person;
mod hand_over;
mod instance_list;
mod interior_bounds;
mod beside;
pub(crate) mod camera;
pub(crate) mod halves;
pub(crate) mod job_room;
pub(crate) mod jobs;
mod latency;
mod loading_frame;
pub(crate) mod order;
#[cfg(test)]
pub(crate) mod program_tests;
pub mod rain;
mod rain_range;
mod ranges;
pub(crate) mod reflections;
mod saved_patch;
pub(crate) mod levels;
pub mod second;
mod small;
pub mod sun_shadow;
mod tables;
mod textures;
pub mod threads;
mod title_code;
pub(crate) mod upscaler;
mod vehicle_lod_distances;
pub mod view_angle;
mod weather;

pub use small::leave_out_levels;

/// Whether an optional change is wanted: yes, unless its switch says no.
fn enabled(name: &str) -> bool {
    std::env::var_os(name).is_none() || VIbe_core::switch::on(name)
}

/// Where the engine has its functions and data.
pub fn places() -> Result<&'static Hooks, String> {
    VIbe_game::hooks::hooks(crate::title::BUILD).ok_or_else(|| "the engine: no table for this build of the game".into())
}

/// What a table must have for this build.
fn known<T>(entry: Option<T>, what: &str) -> Result<T, String> {
    entry.ok_or_else(|| format!("the engine: {what} is not in the table for this build"))
}

/// Puts `ours` before a function of the engine's, which can be called through `original` from then on.
///
/// # Safety
/// `f` is of the program mapped at `base`, of which nothing runs yet, and `ours` has the function's signature.
unsafe fn before(base: usize, f: &Function, ours: usize, original: &AtomicUsize, what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { VIbe_loader::detour(base + f.rva, f.entry, f.rip_relative, ours, original) }.map_err(|e| format!("the engine: {what} at +{:#x}: {e}", f.rva))
}

/// Changes some bytes of the engine's code.
///
/// # Safety
/// `rva` is in the program mapped at `base`, and nobody runs that code now.
unsafe fn change(base: usize, rva: usize, old: &[u8], new: &[u8], what: &str) -> Result<(), String> {
    // SAFETY: by contract; the bytes are compared.
    unsafe { VIbe_loader::patch(base + rva, old, new) }.map_err(|e| format!("the engine: {what} at +{rva:#x}: {e}"))
}

/// The calling thread's block of the program's thread-local data (nought: it has none).
pub(crate) fn thread_block() -> usize {
    let array: usize;
    // SAFETY: the thread's own pointer to its array of blocks.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) array, options(nostack, readonly, preserves_flags)) };
    match VIbe_loader::title_tls_index() {
        // SAFETY: the array has a place for every module with such data.
        Some(slot) if array != 0 => unsafe { ((array + slot as usize * 8) as *const usize).read() },
        _ => 0,
    }
}

/// The calling thread's second context, for lists that run beside the drawing (nought: it has none, or none now; [`beside`]).
pub(crate) fn second_context() -> usize {
    match (places().ok().and_then(|p| p.subrender), thread_block()) {
        (None, _) | (_, 0) => 0,
        // SAFETY: the engine's word in the thread's own block.
        (Some(s), block) => unsafe { ((block + s.beside.second) as *const usize).read() },
    }
}

/// Puts all of them in place.
///
/// # Safety
/// The program of this build ([`crate::title::BUILD`]) is mapped at `base` and nothing of it runs yet; the settings are loaded.
pub unsafe fn install(base: usize) -> Result<(), String> {
    let hooks = places()?;
    // SAFETY: by contract.
    unsafe {
        audio_cmd_ring::start(crate::title::BUILD, base)?;
        ranges::install(base, hooks)?;
        tables::install(base, hooks)?;
        textures::install(base)?;
        small::install(base, hooks)?;
        upscaler::install(base, hooks)?;
        camera::install(base, hooks)?;
        jobs::install(base)?;
        loading_frame::install(base, hooks)?;
        batches::install(base)?;
        // (It compares the loop whose wait the next one may change.)
        hand_over::install(base);
        order::install(base, hooks)?;
        halves::install(base)?;
        effects::install(base)?;
        sun_shadow::install(base)?;
        first_person::install(base, hooks)?;
        view_angle::install(base)?;
        if VIbe_game::settings::second() {
            second::install(base)?;
            levels::install(base)?;
        }
        at_speed::install(base);
        crowds::install(base, hooks)?;
        rain_range::install(base, hooks)?;
        latency::install(base, hooks)?;
        // (Without it Ray Reconstruction has the reflections as the game traces them.)
        if (crate::render::rr::on() || reflections::asked())
            && let Err(why) = reflections::install(base)
        {
            tracing::warn!("{why}");
        }
    }
    instance_list::install(crate::title::BUILD, base);
    // (Guards against ends of the game: each compares its places first, and is left out where one of them differs.)
    event_pool::install(base);
    job_room::install(base);
    vehicle_lod_distances::install(base);
    interior_bounds::install(base);
    addon_records::install(base);
    // (These two only if they are asked for: `VIbe_WEATHER_FIX=1`, `VIbe_RAIN_FIX=1` or the setting.)
    weather::install(base);
    rain::install(base, weather::installed());
    tracing::info!("the engine: every change is in place");
    Ok(())
}
