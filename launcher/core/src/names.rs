//! Files of the title are known by a hash of their names only: no name of a
//! title's file is written down in the launcher.

use std::{fs, path::Path};

/// 64-bit FNV-1a of a name in lower case.
pub(crate) const fn hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        h = (h ^ bytes[i].to_ascii_lowercase() as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    h
}

/// Whether `dir` holds the file whose folders and name have these hashes.
pub(crate) fn has_file(dir: &Path, names: &[u64]) -> bool {
    let Some((first, rest)) = names.split_first() else { return dir.is_file() };
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_str().is_some_and(|n| hash(n) == *first) && has_file(&e.path(), rest))
}
