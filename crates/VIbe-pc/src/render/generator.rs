//! Who makes frames between the engine's, and how many: the options `frame_generation` and `frame_generator`.
//!
//! There are three. NVIDIA's DLSS frame generation comes with Streamline and shows its frames itself ([`super::streamline`]). AMD's FSR makes pictures
//! that wait with the engine's and are shown in their turn ([`super::fsrfg`], [`super::between`]). Intel's XeSS is a chain of window buffers of its own
//! ([`super::xefg`]). Only one of them works at a time. The player may say which; else it is the first that this card can have ([`order`]). One that
//! cannot do it, or as many as are wanted, does what it can or lets the next one do it, and the log says so once.
//!
//! While no frames are generated nobody is looked for, and nothing is loaded.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::{card, fsrfg, streamline, xefg};

/// Who makes them. The numbers are those of the option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Maker {
    Dlss = 1,
    Fsr,
    Xess,
}

const ALL: [Maker; 3] = [Maker::Dlss, Maker::Fsr, Maker::Xess];

impl Maker {
    pub(crate) fn of(number: u32) -> Option<Maker> {
        ALL.into_iter().find(|m| *m as u32 == number)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Maker::Dlss => "DLSS",
            Maker::Fsr => "FSR",
            Maker::Xess => "XeSS",
        }
    }
}

/// How many frames the player wants to each of the engine's, and from whom (0: whoever can).
static WANTED: AtomicU32 = AtomicU32::new(0);
static FROM: AtomicU32 = AtomicU32::new(0);
/// Who makes them now, and how many (`maker << 8 | count`; 0: nobody).
static NOW: AtomicU32 = AtomicU32::new(0);
/// Why somebody who began it does not do it any more.
static GONE: Mutex<[Option<String>; 3]> = Mutex::new([const { None }; 3]);

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The option `frame_generation`; from the next frame on.
pub(crate) fn frames(count: Option<f64>) {
    WANTED.store(count.map_or(0, |n| n.clamp(0.0, 3.0) as u32), Relaxed);
    *held(&GONE) = Default::default();
    settle();
}

/// The option `frame_generator`; from the next frame on.
pub(crate) fn from(maker: Option<f64>) {
    FROM.store(maker.map_or(0, |n| n as u32), Relaxed);
    *held(&GONE) = Default::default();
    settle();
}

/// Who makes frames now, and how many to each of the engine's.
pub(crate) fn now() -> Option<(Maker, u32)> {
    let word = NOW.load(Relaxed);
    Maker::of(word >> 8).map(|maker| (maker, word & 0xFF))
}

/// How many this one makes now.
pub(super) fn of(maker: Maker) -> u32 {
    now().filter(|(who, _)| *who == maker).map_or(0, |(_, count)| count)
}

/// This one cannot do it (any more). The next one does, if there is one, until the player chooses again.
pub(super) fn gave_up(maker: Maker, why: String) {
    held(&GONE)[maker as usize - 1] = Some(why);
    settle();
}

/// Whether this one can be chosen: its files are there, and it has not failed.
pub(crate) fn offered(maker: Maker) -> bool {
    has_files(maker) && held(&GONE)[maker as usize - 1].is_none()
}

/// Whether its files are there; for NVIDIA's, whether it was begun.
pub(crate) fn has_files(maker: Maker) -> bool {
    static FILES: OnceLock<[bool; 2]> = OnceLock::new();
    let [fsr, xess] = *FILES.get_or_init(|| [fsrfg::there(), xefg::there()]);
    match maker {
        Maker::Dlss => streamline::there(),
        Maker::Fsr => fsr,
        Maker::Xess => xess,
    }
}

/// Whether anybody can make frames in this run, as far as is known.
pub(crate) fn there() -> bool {
    ALL.into_iter().any(offered) || now().is_some()
}

/// A present begins: somebody may be missing by now.
pub(super) fn look() {
    if WANTED.load(Relaxed) > 0 {
        settle();
    }
}

/// Who is asked first, if the player does not say. NVIDIA's only does it on cards of its own, and there it is the best there is.
fn order(from: Option<Maker>, intel: bool) -> [Option<Maker>; 4] {
    let [a, b, c] = if intel { [Maker::Xess, Maker::Fsr, Maker::Dlss] } else { ALL };
    [from, Some(a), Some(b), Some(c)]
}

/// The first who can, with as many as he can of those that are wanted; and why each before him cannot. `can`: the most he makes.
fn choose(wanted: u32, from: Option<Maker>, intel: bool, mut can: impl FnMut(Maker) -> Result<u32, String>) -> (Option<(Maker, u32)>, Vec<(Maker, String)>) {
    let mut whys: Vec<(Maker, String)> = Vec::new();
    if wanted == 0 {
        return (None, whys);
    }
    for maker in order(from, intel).into_iter().flatten() {
        if whys.iter().any(|(who, _)| *who == maker) {
            continue;
        }
        match can(maker) {
            Ok(most) if most > 0 => return (Some((maker, wanted.min(most))), whys),
            Ok(_) => whys.push((maker, "it makes none here".into())),
            Err(why) => whys.push((maker, why)),
        }
    }
    (None, whys)
}

/// The most this one makes on this card, or why it makes none. (What takes long is done once.)
fn can(maker: Maker) -> Result<u32, String> {
    if let Some(why) = &held(&GONE)[maker as usize - 1] {
        return Err(why.clone());
    }
    match maker {
        // (The driver says how many it makes only when it does: Streamline holds to that itself.)
        Maker::Dlss => streamline::offered().map(|_| 3),
        Maker::Fsr => fsrfg::ready().map(|()| 1),
        Maker::Xess => xefg::ready(),
    }
}

/// So many times the engine's frames, as the option has it.
fn times(count: u32) -> String {
    format!("{}x", count + 1)
}

/// One line for the log: who does it, and why it is not as the player wants it.
fn told(wanted: u32, now: Option<(Maker, u32)>, whys: &[(Maker, String)]) -> String {
    let whys = whys.iter().map(|(maker, why)| format!("; not {}: {why}", maker.name())).collect::<String>();
    match now {
        None if wanted == 0 => "frame generation: off".into(),
        None => format!("frame generation: nobody can do it{whys}"),
        Some((maker, count)) if count < wanted => {
            format!("frame generation: {} makes {} of the engine's frames, the most it does here ({} is wanted){whys}", maker.name(), times(count), times(wanted))
        }
        Some((maker, count)) => format!("frame generation: {} makes {} of the engine's frames{whys}", maker.name(), times(count)),
    }
}

/// Finds out who makes them from here on.
pub(super) fn settle() {
    static SAID: Mutex<String> = Mutex::new(String::new());
    let Some(card) = card::get() else { return };
    // (One after the other: the settings are changed on another thread than the one that presents.)
    let mut said = held(&SAID);
    let wanted = WANTED.load(Relaxed);
    if wanted == 0 && said.is_empty() {
        return;
    }
    let (now, whys) = choose(wanted, Maker::of(FROM.load(Relaxed)), card.vendor == card::INTEL, can);
    NOW.store(now.map_or(0, |(maker, count)| (maker as u32) << 8 | count), Relaxed);
    streamline::generate(of(Maker::Dlss));
    let line = told(wanted, now, &whys);
    if *said != line {
        tracing::info!("{line}");
        *said = line;
    }
}

// ---- What is shown ----------------------------------------------------------------------------------------------------------------------------

/// The engine's frames that somebody else than Streamline was there for, and all that were shown for them.
static OURS: AtomicU64 = AtomicU64::new(0);
static SHOWN: AtomicU64 = AtomicU64::new(0);

/// One of the engine's frames is over, and so many pictures were shown for it.
pub(super) fn shown(pictures: u32) {
    OURS.fetch_add(1, Relaxed);
    SHOWN.fetch_add(pictures.into(), Relaxed);
}

/// Since the start: the engine's frames, and what was shown for them.
pub(super) fn so_far() -> [u64; 2] {
    [&OURS, &SHOWN].map(|n| n.load(Relaxed))
}

/// So many frames the window shows for one of the engine's in about the last second, and who makes the others; nothing while none are generated. (For
/// one caller, who comes several times a second.)
pub(crate) fn shown_for_one() -> Option<(f32, &'static str)> {
    static SEEN: Mutex<VecDeque<(Instant, [u64; 2])>> = Mutex::new(VecDeque::new());
    let mut seen = held(&SEEN);
    let maker = now().map(|(maker, _)| maker);
    if let None | Some(Maker::Dlss) = maker {
        seen.clear();
        return streamline::shown_for_one().map(|ratio| (ratio, Maker::Dlss.name()));
    }
    let now = (Instant::now(), so_far());
    seen.push_back(now);
    while seen.len() > 2 && now.0 - seen[1].0 >= Duration::from_secs(1) {
        seen.pop_front();
    }
    let [ours, all] = seen[0].1;
    let of = now.1[0].checked_sub(ours).filter(|&n| n > 0)?;
    Some((now.1[1].saturating_sub(all) as f32 / of as f32, maker?.name()))
}

/// What the log says of it now and then; nothing: none of the two were there.
pub(super) fn line() -> Option<String> {
    let [ours, all] = so_far();
    (ours > 0).then(|| {
        let by = now().map_or("nobody now", |(maker, _)| maker.name());
        format!("frame generation ({by}): {ours} of the engine's frames became {all} shown ({:.2} for one)", all as f64 / ours as f64)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type Can = Result<u32, String>;

    fn chosen(wanted: u32, from: Option<Maker>, intel: bool, can: [Can; 3]) -> (Option<(Maker, u32)>, Vec<Maker>) {
        let (now, whys) = choose(wanted, from, intel, |maker| can[maker as usize - 1].clone());
        (now, whys.into_iter().map(|(maker, _)| maker).collect())
    }

    fn not() -> Can {
        Err("no".into())
    }

    #[test]
    fn whoever_is_the_first_that_can_makes_them() {
        use Maker::*;
        let all = || [Ok(3), Ok(1), Ok(3)];
        assert_eq!(chosen(1, None, false, all()), (Some((Dlss, 1)), vec![]));
        assert_eq!(chosen(1, None, false, [not(), Ok(1), Ok(3)]), (Some((Fsr, 1)), vec![Dlss]));
        assert_eq!(chosen(1, None, false, [not(), not(), Ok(1)]), (Some((Xess, 1)), vec![Dlss, Fsr]));
        // On Intel's card its own is the first.
        assert_eq!(chosen(3, None, true, [not(), Ok(1), Ok(3)]), (Some((Xess, 3)), vec![]));
        assert_eq!(chosen(1, None, true, [not(), Ok(1), not()]), (Some((Fsr, 1)), vec![Xess]));
        assert_eq!(chosen(1, None, false, [not(), not(), not()]), (None, vec![Dlss, Fsr, Xess]));
    }

    #[test]
    fn the_one_the_player_wants_is_asked_first_and_others_when_he_cannot() {
        use Maker::*;
        for maker in ALL {
            assert_eq!(chosen(1, Some(maker), false, [Ok(3), Ok(1), Ok(3)]), (Some((maker, 1)), vec![]));
        }
        assert_eq!(chosen(1, Some(Xess), false, [Ok(3), Ok(1), not()]), (Some((Dlss, 1)), vec![Xess]));
        // (He is asked once.)
        assert_eq!(chosen(1, Some(Dlss), false, [not(), not(), not()]), (None, vec![Dlss, Fsr, Xess]));
    }

    #[test]
    fn nobody_makes_more_than_he_can_and_nobody_is_asked_for_none() {
        use Maker::*;
        assert_eq!([1, 2, 3].map(|n| chosen(n, Some(Fsr), false, [Ok(3), Ok(1), Ok(3)]).0), [Some((Fsr, 1)); 3]);
        assert_eq!([1, 2, 3].map(|n| chosen(n, Some(Xess), false, [Ok(3), Ok(1), Ok(2)]).0), [Some((Xess, 1)), Some((Xess, 2)), Some((Xess, 2))]);
        assert_eq!(choose(0, Some(Fsr), false, |_| panic!("nobody is asked")), (None, vec![]));
    }

    #[test]
    fn the_log_says_in_one_line_who_and_why_not_another() {
        let line = told(3, Some((Maker::Fsr, 1)), &[(Maker::Dlss, "no Streamline".into())]);
        assert_eq!(line, "frame generation: FSR makes 2x of the engine's frames, the most it does here (4x is wanted); not DLSS: no Streamline");
        assert_eq!(told(1, Some((Maker::Dlss, 1)), &[]), "frame generation: DLSS makes 2x of the engine's frames");
        assert!(told(1, None, &[(Maker::Fsr, "x".into())]).contains("nobody can do it; not FSR: x"));
        assert_eq!(told(0, None, &[]), "frame generation: off");
    }

    #[test]
    fn a_maker_is_the_options_number() {
        assert_eq!([0, 1, 2, 3, 4].map(Maker::of), [None, Some(Maker::Dlss), Some(Maker::Fsr), Some(Maker::Xess), None]);
    }
}
