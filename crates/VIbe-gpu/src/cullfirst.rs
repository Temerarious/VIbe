//! The title's culling on the card never runs without its pipelines
//! (`VIbe_CULL_FIRST`, on; `=0` or `=off` disables it). Ported from DILIH's
//! `DILIH_CULL_FIRST` (`cullwatch`).
//!
//! Each frame the title builds a depth pyramid, resets its counts and culls
//! into the counts its indirect mesh dispatches read. Its programs are known
//! by parts of their names ([`in_chain`]); the one no such part tells is
//! known by a number made of its whole name.
//!
//! (No whole name of one stands in this source.)
//!
//! What they hand on is what the indirect mesh
//! dispatches read. One of them dropped leaves those draws with another
//! frame's counts: trees and objects flicker in and out. So a pipeline with
//! one of these programs is waited for however long it takes to make (as
//! every pipeline is where the title's watchdog is fed,
//! `crate::pipeline::make`), and `VIbe_SKIP_PIPELINES` does not skip it.

use std::sync::OnceLock;

/// The program name a shader container carries (`group:Name_hash`, ending
/// in `_Wrapped` in the container), as DILIH reads it.
pub(crate) fn program_name(container: &[u8]) -> Option<&str> {
    const END: &[u8] = b"_Wrapped";
    let at = container.windows(END.len()).position(|w| w == END)?;
    let start = container[..at]
        .iter()
        .rposition(|&b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b':'))
        .map_or(0, |i| i + 1);
    (at - start >= 4).then(|| std::str::from_utf8(&container[start..at]).ok()).flatten()
}

/// A program name without its group (`group:`) and its hash suffix (`_445ed429`).
fn bare(name: &str) -> &str {
    let name = name.rsplit(':').next().unwrap_or(name);
    match name.rsplit_once('_') {
        Some((head, tail)) if tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_hexdigit()) => head,
        _ => name,
    }
}

/// Whether the program named `name` builds the depth pyramid, resets the
/// culling's counts or culls (DILIH's `Role::chain`).
pub(crate) fn in_chain(name: &str) -> bool {
    let n = bare(name);
    let has = |s: &str| n.contains(s);
    has("DepthPyramid")
        || has("DownsampleMinDepth")
        || has("HiZ")
        || has("Hiz")
        || has("BatchCull")
        || has("CullMeshlets")
        || has("CulledMeshlet")
        || has("BatchCSCull")
        || has("BatchNoCull")
        || has("CullMaskPass")
        || n.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)) == 0xc1b0_72b0_18c1_8258
}

/// Whether a `stage` shader with `container` is part of the culling chain
/// (compute and pixel programs only, as DILIH).
pub(crate) fn of_container(stage: &str, container: &[u8]) -> bool {
    matches!(stage, "compute" | "pixel") && program_name(container).is_some_and(in_chain)
}

/// `VIbe_CULL_FIRST` (on by default).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::enabled_by_default("VIbe_CULL_FIRST");
        tracing::info!(on, "culling: the title's culling chain waits for its pipelines and is never skipped (VIbe_CULL_FIRST)");
        on
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_from_the_container() {
        assert_eq!(
            program_name(b"\0\x01group:CS_Example_a56bfb9c_Wrapped\0"),
            Some("group:CS_Example_a56bfb9c")
        );
        assert_eq!(program_name(b"nothing here"), None);
    }

    #[test]
    fn the_chain_is_known_by_name() {
        for n in [
            "g:CS_ADepthPyramid_0123abcd",
            "CS_DepthPyramidB",
            "PS_ADownsampleMinDepth",
            "CS_ABatchCull",
            "CS_BatchCullB",
            "CS_ACulledMeshlets",
            "CS_CulledMeshletB",
            "CS_ABatchCSCullB",
            "x:CS_ABatchCullB_deadbeef",
            "CS_CBatchCull",
            "CS_ACullMaskPass",
        ] {
            assert!(in_chain(n), "{n}");
        }
        for n in ["CS_ExampleA", "CS_ExampleB", "PS_ExampleC", "CS_ExampleD_0123abcd"] {
            assert!(!in_chain(n), "{n}");
        }
        assert!(of_container("compute", b"a:CS_CBatchCull_0123abcd_Wrapped"));
        assert!(!of_container("vertex", b"a:CS_CBatchCull_0123abcd_Wrapped"));
    }
}
