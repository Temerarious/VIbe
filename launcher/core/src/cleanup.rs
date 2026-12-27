//! The size of the compiled pipelines, and their clean-up from the Download
//! manager.
//!
//! Only files that VIbe 2.0 names itself and makes again on its own are ever
//! deleted, directly in `pipelines/pc` of its cache: the driver's compiled
//! pipelines (`pipelines.bin` with its list) and the notes of what is ready
//! (`finished-*.bin`, `ready-*.bin`). The recorded lists of pipelines beside
//! them stay, so that everything can be made again. Links are never followed,
//! and the cache of VIbe 1.0 is not touched.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Result, ensure};
use serde::Serialize;

use crate::{bases, config::validate_path, save_import::plain_dir};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Amount {
    pub files: u64,
    pub bytes: u64,
}

impl Amount {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Cleaned {
    pub deleted: Amount,
    /// Files that could not be deleted (in use, or not ours to delete).
    pub kept: u64,
}

fn made_again(name: &str) -> bool {
    matches!(name, "pipelines.bin" | "pipelines.list")
        || (name.ends_with(".bin") && (name.starts_with("finished-") || name.starts_with("ready-")))
}

/// The compiled pipelines' files. The notes come first: a clean-up cut short
/// leaves none that says something is ready that is gone.
fn compiled(cache: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let pipelines = bases::cache_dir(cache).join("pipelines");
    let dir = pipelines.join("pc");
    let mut found = Vec::new();
    if !plain_dir(&pipelines) || !plain_dir(&dir) {
        return Ok(found);
    }
    for file in fs::read_dir(&dir)? {
        let file = file?;
        // DirEntry::metadata does not follow links.
        let Ok(meta) = file.metadata() else { continue };
        if meta.is_file() && !crate::save_import::linked(&meta) && file.file_name().to_str().is_some_and(made_again) {
            found.push((file.path(), meta.len()));
        }
    }
    found.sort_by_key(|(path, _)| path.file_stem().is_some_and(|name| name == "pipelines"));
    Ok(found)
}

pub fn usage(cache: &Path) -> Result<Amount> {
    validate_path("cacheDir", cache)?;
    let mut all = Amount::default();
    compiled(cache)?.iter().for_each(|(_, bytes)| all.add(*bytes));
    Ok(all)
}

/// Deletes the compiled pipelines. The caller makes sure that neither the
/// title nor a setup runs.
pub fn clean(cache: &Path) -> Result<Cleaned> {
    validate_path("cacheDir", cache)?;
    ensure!(plain_dir(cache), "The cache folder does not exist yet.");
    let mut done = Cleaned::default();
    for (path, bytes) in compiled(cache)? {
        match fs::remove_file(path) {
            Ok(()) => done.deleted.add(bytes),
            Err(_) => done.kept += 1,
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: [&str; 4] = ["pipelines.bin", "pipelines.list", "finished-nv-01.bin", "ready-02.bin"];

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn compiled_pipelines_go_and_everything_else_stays() {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("cache");
        let dir = cache.join("bases/vibe-2.0/pipelines/pc");
        for name in OURS {
            write(&dir.join(name), &[1; 10]);
        }
        let others = [
            "bases/vibe-2.0/pipelines/pc/created.bin",
            "bases/vibe-2.0/pipelines/pc/drawn.bin",
            "bases/vibe-2.0/pipelines/pc/collected.txt",
            "bases/vibe-2.0/pipelines/pc/ready-notes.txt",
            "bases/vibe-2.0/pipelines/pc/fidelity/ready-01.bin",
            "bases/vibe-2.0/pipelines/pipelines.bin",
            "bases/vibe-2.0/dstorage/data.bin",
            // VIbe 1.0's.
            "pipelines/pc/pipelines.bin",
            "pipelines/blobs/warm.bin",
            "shaders/ab/x",
        ];
        for other in others {
            write(&cache.join(other), b"keep");
        }
        assert_eq!(usage(&cache).unwrap(), Amount { files: 4, bytes: 40 });
        assert_eq!(compiled(&cache).unwrap()[2..].iter().filter(|(p, _)| p.file_stem().unwrap() == "pipelines").count(), 2);
        assert_eq!(clean(&cache).unwrap(), Cleaned { deleted: Amount { files: 4, bytes: 40 }, kept: 0 });
        assert_eq!(usage(&cache).unwrap(), Amount::default());
        for other in others {
            assert!(cache.join(other).is_file(), "{other}");
        }
        assert_eq!(clean(&cache).unwrap(), Cleaned::default());
    }

    #[test]
    fn a_missing_cache_is_empty_and_relative_paths_are_refused() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("none");
        assert_eq!(usage(&missing).unwrap(), Amount::default());
        assert!(clean(&missing).is_err());
        assert!(!missing.exists());
        assert!(clean(Path::new("cache")).is_err());
    }
}
