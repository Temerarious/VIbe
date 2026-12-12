#![allow(non_snake_case)] // crate is named VIbe_*
//! Everything specific to the title: its container formats, build
//! identities, and the hooks we place in its code (located by per-build
//! offsets or byte-pattern signatures). What may and may not be stored here
//! is defined in docs/asset-policy.md.

pub mod heap;
pub mod locks;
pub mod sgd5;

/// A specific build of the title executable we know how to run.
#[derive(Debug, Clone, Copy)]
pub struct KnownBuild {
    /// Our own label, e.g. "1.0.0 retail".
    pub label: &'static str,
    /// The build's key ([`build_key`]).
    pub key: &'static str,
}

/// Builds we support.
pub const KNOWN_BUILDS: &[KnownBuild] = &[KnownBuild {
    label: "retail",
    key: "780e12cd9cd4766451cac342d9a53686d829c702f78d60c1a563fd79626e1da1",
}];

/// A build's key: the BLAKE3 hash of the hex of its executable's BLAKE3 hash
/// (lower case). The build tables hold keys, not the executables' hashes.
pub fn build_key(blake3_hex: &str) -> String {
    blake3::hash(blake3_hex.trim().to_ascii_lowercase().as_bytes()).to_hex().to_string()
}

/// Looks up a build by the BLAKE3 hash of its executable.
pub fn identify(blake3_hex: &str) -> Option<&'static KnownBuild> {
    let key = build_key(blake3_hex);
    KNOWN_BUILDS.iter().find(|b| b.key == key)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys_are_the_hash_of_the_hash_in_lower_case() {
        let hex = "AB".repeat(32);
        assert_eq!(super::build_key(&hex), super::build_key(&hex.to_ascii_lowercase()));
        assert_eq!(super::build_key(&hex).len(), 64);
        assert!(super::identify(&"0".repeat(64)).is_none());
    }
}
