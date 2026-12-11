//! The title's budget for streamed memory, which it is told to keep lower
//! to fit the card (`VIbe_STREAM_BUDGET_MB`, off without it), and a line in
//! the log once a minute of what it streams against that budget.
//!
//! What the title does (the title's image, offsets, build [`BUILD`]):
//!
//! - Its graphics init sets the budgets of its streaming pool once, by the
//!   console it sees, sized for that console's memory: the pool's (eight
//!   bytes at +0x9c3e060) and one for each of [`CATEGORIES`] categories
//!   (eight bytes each from +0x98d26e0). It asks the system nothing. What
//!   the pool holds is counted at +0x98d26d8.
//! - Its pager refuses a hand-out that would take the pool past its budget,
//!   and its fit lowers the level caps of the lowest-priority owners of a
//!   category that is over its budget.
//!
//! What the card holds of streamed textures follows what the title streams,
//! and a card with less memory than the console runs over its budget: the
//! RTX 3060's 6.7-hour run (docs/findings.md) went from about 9 frames a
//! second to about 3 once it did, its new textures refused. The budgets are
//! the title's own means of streaming less. Lowering the pool's alone would
//! refuse loads without telling the fit what to thin, so the categories are
//! lowered in the same ratio, each a multiple of 64 KiB, as the title counts
//! its use. Only lower: a budget asked for at or above the title's leaves
//! the title's.
//!
//! The budgets lie in the image's zero-filled data, so they read 0 until the
//! init sets them. A thread looks every millisecond until then, waits for
//! the init to have set the categories too, and writes the lowered values,
//! before the title streams anything to speak of (a hand-out made before
//! that is thinned by the title's fit afterwards, as when its use is past
//! its budget on the console). It looks once a second after that, in case
//! the title sets them again.
//!
//! The offsets are the ones a VTLE build (GPL-3.0) found for
//! this build (its `stream_pager` table), where the same lowering is done in
//! place of the pager's init (`pager::lower_budget`). The names are ours.

use std::time::{Duration, Instant};

/// The build the offsets are for: BLAKE3 of the executable, hex.
pub const BUILD: &str = "780e12cd9cd4766451cac342d9a53686d829c702f78d60c1a563fd79626e1da1";
/// The pool's budget, in bytes (eight bytes).
const POOL_BUDGET: usize = 0x9C3_E060;
/// What the pool holds, in bytes (eight bytes).
const POOL_USED: usize = 0x98D_26D8;
/// The categories' budgets, in bytes ([`CATEGORIES`] of eight bytes).
const CATEGORY_BUDGETS: usize = 0x98D_26E0;
/// The title's streaming categories, each with a budget of its own.
pub const CATEGORIES: usize = 10;
/// The title counts its use in 64 KiB pages.
const PAGE: u64 = 64 << 10;
/// How long the init is waited for before the thread gives up.
const WAIT_FOR_INIT: Duration = Duration::from_secs(600);
/// How often the title's use is written to the log.
const REPORT_EVERY: Duration = Duration::from_secs(60);

/// The pool budget asked for (`VIbe_STREAM_BUDGET_MB`), in bytes: `None`
/// when unset, 0 or not a number.
pub fn asked() -> Option<u64> {
    let mb = std::env::var("VIbe_STREAM_BUDGET_MB").ok()?.trim().parse::<u64>().ok()?;
    (mb > 0).then_some(mb.saturating_mul(1 << 20))
}

/// The budgets lowered to `asked` bytes from the title's `pool` and
/// `categories`: the pool's, and each category's in the same ratio, each a
/// multiple of 64 KiB. `None` when `asked` is not below the pool's budget,
/// or that is not set.
pub fn lowered(pool: u64, categories: [u64; CATEGORIES], asked: u64) -> Option<(u64, [u64; CATEGORIES])> {
    let asked = asked & !(PAGE - 1);
    if pool == 0 || asked == 0 || asked >= pool {
        return None;
    }
    let scaled = categories.map(|c| ((u128::from(c) * u128::from(asked) / u128::from(pool)) as u64) & !(PAGE - 1));
    Some((asked, scaled))
}

/// Starts the thread that writes what the title streams to the log once a
/// minute, and lowers its budgets to `asked` bytes if asked, for the title
/// mapped at `base` (`size` bytes) from the executable whose BLAKE3 is
/// `hash` (hex). `Err`: not the build the offsets are for, nothing started.
///
/// # Safety
///
/// `base` is the start of the mapped image of that executable, which stays
/// mapped while the title runs.
pub unsafe fn start(base: usize, size: usize, hash: &str, asked: Option<u64>) -> Result<(), String> {
    if !hash.eq_ignore_ascii_case(BUILD) {
        return Err("no offsets of the title's streaming budgets for this build".into());
    }
    let ends = [POOL_BUDGET + 8, POOL_USED + 8, CATEGORY_BUDGETS + CATEGORIES * 8];
    if ends.iter().any(|&end| end > size) {
        return Err("the image is smaller than the offsets of the streaming budgets".into());
    }
    std::thread::Builder::new()
        .name("stream budget".into())
        .spawn(move || watch(base, asked))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Eight bytes of the title's data at `base + rva`.
fn read(base: usize, rva: usize) -> u64 {
    // SAFETY: an offset checked against the image's size in `start`, eight
    // bytes aligned, in the image's data, which stays mapped.
    unsafe { ((base + rva) as *const u64).read_volatile() }
}

fn write(base: usize, rva: usize, value: u64) {
    // SAFETY: as for `read`; the title's own writable data, and an aligned
    // eight-byte store is whole for its readers.
    unsafe { ((base + rva) as *mut u64).write_volatile(value) }
}

fn categories(base: usize) -> [u64; CATEGORIES] {
    std::array::from_fn(|i| read(base, CATEGORY_BUDGETS + i * 8))
}

fn mb(bytes: u64) -> u64 {
    bytes >> 20
}

fn list(values: &[u64; CATEGORIES]) -> String {
    values.iter().map(|&v| mb(v).to_string()).collect::<Vec<_>>().join(", ")
}

fn watch(base: usize, asked: Option<u64>) {
    let began = Instant::now();
    while read(base, POOL_BUDGET) == 0 {
        if began.elapsed() > WAIT_FOR_INIT {
            tracing::warn!("streamed memory: the title set no pool budget in ten minutes; nothing is reported or lowered");
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // The init sets the categories with the pool's: let it finish.
    std::thread::sleep(Duration::from_millis(20));
    let mut ours: Option<u64> = None;
    let mut reported = Instant::now();
    loop {
        let own = read(base, POOL_BUDGET);
        if ours != Some(own) {
            // Set by the title: the first time, or again.
            let own_categories = categories(base);
            let used = mb(read(base, POOL_USED));
            match asked.map(|asked| (asked, lowered(own, own_categories, asked))) {
                Some((_, Some((pool, lowered_categories)))) => {
                    for (i, &budget) in lowered_categories.iter().enumerate() {
                        write(base, CATEGORY_BUDGETS + i * 8, budget);
                    }
                    write(base, POOL_BUDGET, pool);
                    ours = Some(pool);
                    tracing::info!(
                        "streamed memory: the title's pool budget lowered from {} MB to {} MB (VIbe_STREAM_BUDGET_MB), \
                         its category budgets from {} MB to {} MB; {used} MB in the pool",
                        mb(own),
                        mb(pool),
                        list(&own_categories),
                        list(&lowered_categories)
                    );
                }
                Some((asked, None)) => {
                    ours = Some(own);
                    tracing::warn!(
                        "streamed memory: the budget asked for ({} MB, VIbe_STREAM_BUDGET_MB) is not below the title's \
                         ({} MB), which stays",
                        mb(asked),
                        mb(own)
                    );
                }
                None => {
                    ours = Some(own);
                    tracing::info!(
                        "streamed memory: the title's own pool budget is {} MB, its category budgets {} MB; {used} MB in \
                         the pool (VIbe_STREAM_BUDGET_MB lowers them)",
                        mb(own),
                        list(&own_categories)
                    );
                }
            }
        }
        if reported.elapsed() >= REPORT_EVERY {
            reported = Instant::now();
            tracing::info!(
                "streamed memory: {} MB in the title's pool of a {} MB budget",
                mb(read(base, POOL_USED)),
                mb(read(base, POOL_BUDGET))
            );
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1 << 20;

    #[test]
    fn the_pool_and_its_categories_come_down_together() {
        let categories = [4000 * MIB, 1000 * MIB, 0, 512 * MIB, 64 * MIB, 3 * MIB, 0, 0, 0, 100 * MIB];
        let (pool, lowered) = lowered(6000 * MIB, categories, 3000 * MIB).unwrap();
        assert_eq!(pool, 3000 * MIB);
        assert_eq!(lowered[0], 2000 * MIB);
        assert_eq!(lowered[1], 500 * MIB);
        assert_eq!(lowered[2], 0);
        assert_eq!(lowered[3], 256 * MIB);
        // Each a multiple of 64 KiB, as the title counts.
        assert!(lowered.iter().all(|c| c % PAGE == 0));
        assert_eq!(lowered[5], 1536 << 10);
    }

    #[test]
    fn only_lower() {
        let categories = [100 * MIB; CATEGORIES];
        assert_eq!(lowered(3000 * MIB, categories, 3000 * MIB), None);
        assert_eq!(lowered(3000 * MIB, categories, 4000 * MIB), None);
        assert_eq!(lowered(0, categories, 2000 * MIB), None, "not set by the title yet");
        assert_eq!(lowered(3000 * MIB, categories, 1000), None, "under one page");
        // An asked budget off the page is taken down to it.
        assert_eq!(lowered(3000 * MIB, categories, 2000 * MIB + 5).map(|(p, _)| p), Some(2000 * MIB));
    }
}
