//! Where the engine goes on in another list though nothing asks for it (`VIbe_FIX_CUTS`, [`fixes::cuts`]).
//!
//! A pass of the engine's says its number as it begins. If that is another than the one before, the engine ends the list it is at and goes on in the next, by
//! which a console's tools can tell the passes apart. And for some passes it writes a word of its own, from which it knows after a crash how far the card came.
//! Nobody waits for that one, and it is written when a whole batch of lists is through ([`super::submit::Order::Note`]).
//!
//! One more list costs the card some microseconds in which it does nothing, and the thread that records it binds everything anew. So the engine's list goes on
//! there, and ours with it: both stay in the batch they were in, so a word never says more than is done. What the end of a list did is still done: what comes
//! waits for all that came before ([`Recorder::joins`](super::recorder::Recorder::joins)).
//!
//! Taken from another port under the GPL-3.0-or-later.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::fixes;

/// Numbers said, and words written that nobody waits for, while lists went on there.
static SAID: AtomicU64 = AtomicU64::new(0);
static WORDS: AtomicU64 = AtomicU64::new(0);
/// How often a list of ours ended for each of what still ends one, by its place in the table of what is passed on ([`super::hooks`]).
static ENDED: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

/// A pass says its number: whether the list goes on.
pub(super) fn goes_on() -> bool {
    let on = fixes::cuts();
    SAID.fetch_add(u64::from(on), Relaxed);
    on
}

/// A word is written that nobody waits for: whether the list goes on.
pub(super) fn goes_on_behind_a_word() -> bool {
    let on = fixes::cuts();
    WORDS.fetch_add(u64::from(on), Relaxed);
    on
}

/// A list with something in it ends for this.
pub(super) fn ended(what: usize) {
    if let Some(n) = ENDED.get(what) {
        n.fetch_add(1, Relaxed);
    }
}

/// For the log. (`names`: of what ends lists.)
pub(super) fn line<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let n = |v: &AtomicU64| v.load(Relaxed);
    let ended: Vec<String> = names.zip(&ENDED).filter(|(_, times)| n(times) != 0).map(|(name, times)| format!("{} for {name}", n(times))).collect();
    format!("cuts: lists went on over {} numbers of passes and {} words nobody waits for; they ended {}", n(&SAID), n(&WORDS), ended.join(", "))
}
