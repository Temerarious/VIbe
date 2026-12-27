//! The programs that are Fidelity's here, and what each does another way (`docs/FIDELITY.md`, "Programs").
//!
//! Only what Ray Reconstruction is better for: all else Fidelity changed is not here, and none of these serves without it ([`super::words::expected`]).
use super::super::desc::Stage::{self, Compute};
use super::written::Written;

/// Those Fidelity's translator makes another way, by its rules for single programs (`larp-shader`, `emit/by_hash`).
const TRANSLATED: &[(u64, Stage)] = &[
    // Which pixels are to have reflections: both halves of a tile agree.
    (0xf0c9_1b4d_2578_f5bf, Compute),
];

/// Programs that hand something on to each other another way than the pack's do: all of a group are Fidelity's, or none.
const TOGETHER: &[&[(u64, Stage)]] = &[
    // (None now: the programs they fed are not part of this source.)
];

/// Those that do another thing than the pack's only while Ray Reconstruction takes the frames ([`super::words`]): what they hand on is then the rays'
/// own, not cleaned of noise before it is cleaned.
const FOR_RAY_RECONSTRUCTION: &[(u64, Stage)] = &[
    (0x03e3_e267_83a5_799b, Compute), // compute_program_028
    (0x7168_dd78_1ca7_efb9, Compute), // compute_program_063
    (0xfd83_93c7_f4e0_e3da, Compute), // the opaque ray pre-pass
    (0x6338_1c32_50b2_87fa, Compute), // title_program_042
    (0xff6f_df23_ce0b_9048, Compute), // title_program_043
    (0x7188_3e40_620a_567a, Compute), // compute_program_025
    (0x4031_c6c0_5fa7_ec48, Compute), // compute_program_027
    (0xdce0_85c0_7b94_14b6, Compute), // title_program_044
    (0x1069_ceb5_74bc_92ca, Compute), // compute_program_030 (glass)
    // The water's reflections: their resolve, and the two that place their rays. (None of them draws the water itself.)
    (0x441c_0b39_40dd_fa2d, Compute),
    (0x0494_59e0_c78e_0d50, Compute),
    (0x1127_6d0c_8bbe_180a, Compute),
];

/// Those written by hand. None come with this source: what stood here was made from programs of the title's.
const WRITTEN: &[(u64, Written)] = &[];

pub(super) fn has(hash: u64, stage: Stage) -> bool {
    TRANSLATED.contains(&(hash, stage)) || FOR_RAY_RECONSTRUCTION.contains(&(hash, stage)) || (stage == Compute && WRITTEN.iter().any(|w| w.0 == hash))
}

pub(super) fn written(hash: u64, stage: Stage) -> Option<&'static Written> {
    WRITTEN.iter().find(|w| w.0 == hash && stage == Compute).map(|w| &w.1)
}

/// The group a program is in, and its number.
pub(super) fn together(hash: u64, stage: Stage) -> Option<(usize, &'static [(u64, Stage)])> {
    TOGETHER.iter().copied().enumerate().find(|(_, group)| group.contains(&(hash, stage)))
}

/// All that a program here comes of besides the translator.
pub(super) fn feed(to: &mut dyn FnMut(&[u8])) {
    TRANSLATED.iter().chain(FOR_RAY_RECONSTRUCTION).for_each(|(hash, _)| to(&hash.to_le_bytes()));
    TOGETHER.iter().for_each(|group| to(&group.iter().flat_map(|(hash, _)| hash.to_le_bytes()).collect::<Vec<_>>()));
    for (hash, w) in WRITTEN {
        [&hash.to_le_bytes()[..], w.code, w.views.as_bytes()].into_iter().for_each(&mut *to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_program_stands_in_the_list_once() {
        let mut all: Vec<(u64, Stage)> =
            TRANSLATED.iter().chain(FOR_RAY_RECONSTRUCTION).copied().chain(WRITTEN.iter().map(|w| (w.0, Compute))).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
        assert!(all.iter().all(|&(hash, stage)| has(hash, stage)));
        assert!(!has(0, Compute) && !has(all[0].0, Stage::Quad));
    }

    #[test]
    fn a_program_is_in_one_group_at_the_most_and_none_of_a_group_is_missing() {
        let mut all: Vec<(u64, Stage)> = TOGETHER.concat();
        assert!(all.iter().all(|&(hash, stage)| has(hash, stage)));
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
        assert_eq!(together(0x34fb_51b8_a031_2e82, Compute), None);
    }
}
